use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{Datelike, Local};
use fast_qr::convert::svg::SvgBuilder;
use fast_qr::qr::QRBuilder;
use rand::Rng;
use serde::Deserialize;
use std::path::PathBuf;
use tokio::process::Command;
use tokio::{
    fs,
    time::{timeout, Duration},
};

use crate::db::{queries, Db};
use crate::i18n::{self, Lang, Ui};
use crate::scheduler::{self, WeekAssignment};

const KEHRKRAFT_SVG: &[u8] = include_bytes!("../../kehrkraft.svg");

// Barlow (OFL) TrueType files for the PDF: the browser UI serves subsetted
// woff2 from /static, but Typst reads TTF/OTF from disk, so the PDF bundles
// the same typeface and gets it via --font-path. Only the weights the Typst
// template uses are compiled in (regular text and bold headers); add more
// files here and to the spool step below when other weights are needed.
// Source: https://github.com/google/fonts/tree/main/ofl/barlow (OFL 1.1,
// license copy next to the files under assets/typst/fonts/).
const BARLOW_REGULAR: &[u8] = include_bytes!("../../assets/typst/fonts/Barlow-Regular.ttf");
const BARLOW_BOLD: &[u8] = include_bytes!("../../assets/typst/fonts/Barlow-Bold.ttf");

fn escape_typst_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Sanitize a string for use in a Content-Disposition filename.
pub(crate) fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Typst source for one column of the schedule table. `info` is true for rows
/// that are not part of `year` (shown greyed out; see the template). Dates
/// use the UI language's format (German 2-digit year, English ISO).
fn rows_source(year: i32, rows: &[&WeekAssignment], ui: Ui) -> String {
    let fmt = match ui.lang {
        Lang::De => "%d.%m.%y",
        Lang::En => "%Y-%m-%d",
    };
    let parts: Vec<String> = rows
        .iter()
        .map(|w| {
            let name = escape_typst_str(w.assignee_name.as_deref().unwrap_or(""));
            format!(
                "(week: {}, start: \"{}\", end: \"{}\", name: \"{}\", info: {})",
                w.iso_week,
                w.start.format(fmt),
                w.end.format(fmt),
                name,
                w.year != year
            )
        })
        .collect();
    format!("(\n{}\n)", parts.join(",\n"))
}

/// Split a year's schedule into two equally sized columns.
///
/// Both columns always start/end with greyed reference rows from the
/// neighbouring years so tenants can verify that the rotation continues: the
/// last week of the previous year sits at the top of the left column, and the
/// first week(s) of the next year at the bottom of the right column. For a
/// 53-week year two next-year rows are needed to make both columns the same
/// length (mirroring the reference Kehrwoche.ods layout); for a 52-week year
/// one suffices.
fn balanced_columns<'a>(
    prev: &'a [WeekAssignment],
    current: &'a [WeekAssignment],
    next: &'a [WeekAssignment],
) -> (Vec<&'a WeekAssignment>, Vec<&'a WeekAssignment>) {
    let n = current.len();
    // One grey previous-year row always; enough grey next-year rows to keep
    // the total row count even so both columns have the same length.
    let next_grey = if n.is_multiple_of(2) { 1 } else { 2 };
    let rows_per_column = (n + 1 + next_grey) / 2;
    let left_current = rows_per_column - 1;

    let mut left = Vec::with_capacity(rows_per_column);
    left.push(
        prev.last()
            .expect("an ISO year always has at least one week"),
    );
    left.extend(current[..left_current].iter());

    let mut right = Vec::with_capacity(rows_per_column);
    right.extend(current[left_current..].iter());
    right.extend(next[..next_grey].iter());

    (left, right)
}

/// Query parameters accepted by the public PDF endpoint.
#[derive(Debug, Deserialize)]
pub struct PdfQuery {
    /// Calendar year to render; defaults to the current year when omitted.
    pub year: Option<i32>,
}

/// Resolve the requested PDF year. Omitted falls back to the current year;
/// an out-of-range value is rejected so the template never gets a nonsense
/// year (which would make the schedule computation fail or format oddly).
fn resolve_year(requested: Option<i32>) -> Result<i32, &'static str> {
    match requested {
        None => Ok(Local::now().year()),
        Some(year) if (1970..=9999).contains(&year) => Ok(year),
        Some(_) => Err("Invalid year"),
    }
}

/// Absolute link for the QR code on the PDF; empty when no public URL is
/// configured (the template then renders a placeholder instead of a QR code).
/// The link carries the rendered year so a printed sheet always points at its
/// own schedule, even when generated ahead of the calendar year. It targets
/// the public HTML page (with the site header, footer and year navigation),
/// which embeds the PDF itself.
fn pdf_url_for(public_url: Option<&str>, secret_slug: &str, year: i32) -> String {
    public_url
        .map(|base| format!("{}/p/{}?year={}", base, secret_slug, year))
        .unwrap_or_default()
}

/// Absolute link for the iCal feed shown as the second QR code on the PDF;
/// empty when no public URL is configured (see [`pdf_url_for`]).
fn ical_url_for(public_url: Option<&str>, secret_slug: &str) -> String {
    public_url
        .map(|base| format!("{}/p/{}/kehrwoche.ics", base, secret_slug))
        .unwrap_or_default()
}

/// Askama template for the public plan page: the site chrome around an
/// embedded PDF, plus year navigation.
#[derive(Template)]
#[template(path = "public/kehrwoche.html")]
struct PublicPdfPageTemplate {
    building_name: String,
    secret_slug: String,
    year: i32,
    year_str: String,
    prev_year: i32,
    prev_year_str: String,
    next_year: i32,
    next_year_str: String,
    current_year_str: String,
    show_current: bool,
    ui: Ui,
}

fn render<T: Template>(t: T) -> Response {
    match t.render() {
        Ok(html) => axum::response::Html(html).into_response(),
        Err(err) => {
            tracing::error!(%err, "template render failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "Template render error").into_response()
        }
    }
}

/// Public plan page: the PDF wrapped in the usual site header and footer,
/// with buttons to the previous, current (when not already shown) and next
/// year. The `.pdf` endpoint stays untouched for embedding and direct
/// printing/downloading.
pub async fn public_pdf_page(
    Path(secret_slug): Path<String>,
    Query(query): Query<PdfQuery>,
    State(pool): State<Db>,
    ui: Ui,
) -> impl IntoResponse {
    let building = match queries::get_building_by_slug(&pool, &secret_slug).await {
        Ok(Some(b)) => b,
        Ok(None) => return (StatusCode::NOT_FOUND, "Building not found").into_response(),
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response(),
    };

    let year = match resolve_year(query.year) {
        Ok(year) => year,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let current_year = Local::now().year();
    let template = PublicPdfPageTemplate {
        building_name: building.name,
        secret_slug: building.secret_slug,
        year,
        year_str: year.to_string(),
        prev_year: year - 1,
        prev_year_str: (year - 1).to_string(),
        next_year: year + 1,
        next_year_str: (year + 1).to_string(),
        current_year_str: current_year.to_string(),
        show_current: year != current_year,
        ui,
    };
    render(template)
}

pub async fn public_pdf(
    Path(secret_slug): Path<String>,
    Query(query): Query<PdfQuery>,
    State(pool): State<Db>,
    State(public_url): State<Option<String>>,
    ui: Ui,
) -> impl IntoResponse {
    // Lookup building by secret slug
    let building = match queries::get_building_by_slug(&pool, &secret_slug).await {
        Ok(Some(b)) => b,
        Ok(None) => return (StatusCode::NOT_FOUND, "Building not found").into_response(),
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response(),
    };

    // Compute the schedules surrounding the requested year: the neighboring
    // years provide the grey reference rows that show the rotation continues
    // across the year boundary and balance the columns.
    let year = match resolve_year(query.year) {
        Ok(year) => year,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let schedule = match scheduler::schedule_for_year(&building.id, year, &pool).await {
        Ok(s) => s,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to compute schedule",
            )
                .into_response()
        }
    };
    let prev_schedule = match scheduler::schedule_for_year(&building.id, year - 1, &pool).await {
        Ok(s) => s,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to compute schedule",
            )
                .into_response()
        }
    };
    let next_schedule = match scheduler::schedule_for_year(&building.id, year + 1, &pool).await {
        Ok(s) => s,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to compute schedule",
            )
                .into_response()
        }
    };

    let (left_rows, right_rows) = balanced_columns(&prev_schedule, &schedule, &next_schedule);

    // Absolute links for the QR codes; empty when no public URL is
    // configured, in which case the template renders placeholders instead.
    let mut pdf_url = pdf_url_for(public_url.as_deref(), &secret_slug, year);
    let mut ical_url = ical_url_for(public_url.as_deref(), &secret_slug);

    // Prepare a per-request temp directory
    let mut rnd_bytes = [0u8; 8];
    rand::rng().fill_bytes(&mut rnd_bytes);
    let rnd = u64::from_le_bytes(rnd_bytes);
    let tmp_dir: PathBuf =
        std::env::temp_dir().join(format!("kehrkraft-{}-{}", std::process::id(), rnd));

    if fs::create_dir_all(&tmp_dir).await.is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to create temp dir",
        )
            .into_response();
    }

    // Write Typst template, the logo (lives next to the template so the
    // compile below can resolve it with a relative path), and the bundled
    // Barlow fonts that kehrwoche.typ selects as the document font.
    let template = include_str!("../../assets/typst/kehrwoche.typ");
    if fs::write(tmp_dir.join("kehrwoche.typ"), template)
        .await
        .is_err()
        || fs::write(tmp_dir.join("logo.svg"), KEHRKRAFT_SVG)
            .await
            .is_err()
        || fs::write(tmp_dir.join("Barlow-Regular.ttf"), BARLOW_REGULAR)
            .await
            .is_err()
        || fs::write(tmp_dir.join("Barlow-Bold.ttf"), BARLOW_BOLD)
            .await
            .is_err()
    {
        let _ = fs::remove_dir_all(&tmp_dir).await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to write template",
        )
            .into_response();
    }

    // Generate the QR codes pointing at the PDF itself and at the iCal feed.
    for (target_url, filename) in [(&mut pdf_url, "qr.svg"), (&mut ical_url, "qr_ical.svg")] {
        if target_url.is_empty() {
            continue;
        }
        match QRBuilder::new(target_url.as_str()).build() {
            Ok(qr) => {
                let svg = SvgBuilder::default().to_str(&qr);
                if fs::write(tmp_dir.join(filename), svg.as_bytes())
                    .await
                    .is_err()
                {
                    let _ = fs::remove_dir_all(&tmp_dir).await;
                    return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to write QR code")
                        .into_response();
                }
            }
            Err(err) => {
                tracing::warn!(%err, "QR code generation failed; rendering the PDF without a QR code");
                target_url.clear();
            }
        }
    }

    // Build wrapper Typst source
    let building_name_escaped = escape_typst_str(&building.name);
    let left_rows_src = rows_source(year, &left_rows, ui);
    let right_rows_src = rows_source(year, &right_rows, ui);
    // Version and commit of the running binary, baked in at compile time
    let footer_created = i18n::msgf(
        ui.lang,
        "pdf.footer_created",
        &[crate::VERSION, crate::GIT_SHA],
    );
    let updated = Local::now().format(i18n::date_format(ui.lang)).to_string();
    let footer_as_of = i18n::msgf(ui.lang, "pdf.footer_as_of", &[&updated]);
    let col_from = i18n::msg(ui.lang, "pdf.col_from");
    let col_to = i18n::msg(ui.lang, "pdf.col_to");
    let qr_pdf = i18n::msg(ui.lang, "pdf.qr_pdf");
    let qr_ical = i18n::msg(ui.lang, "pdf.qr_ical");
    let wrapper_src = format!(
        r#"#import "kehrwoche.typ": kehrwoche

// Same typeface as the web UI (Barlow); the TTFs sit next to the wrapper.
#set text(font: "Barlow")

#set page(
  paper: "a4",
  margin: (top: 1.7cm, bottom: 1.5cm, x: 1.6cm),
  footer: [
    #set text(8pt)
    #columns(2)[
      #set align(left)
      {footer_created}
      #colbreak()
      #set align(right)
      {footer_as_of}
    ]
  ]
)

#let building_name = "{building_name}"
#let year = {year}
#let left_rows = {left_rows}
#let right_rows = {right_rows}
#let pdf_url = "{pdf_url}"
#let ical_url = "{ical_url}"
#let col_from = "{col_from}"
#let col_to = "{col_to}"
#let qr_pdf_caption = "{qr_pdf}"
#let qr_ical_caption = "{qr_ical}"

#kehrwoche(
  building_name: building_name,
  year: year,
  left_rows: left_rows,
  right_rows: right_rows,
  pdf_url: pdf_url,
  ical_url: ical_url,
  col_from: col_from,
  col_to: col_to,
  qr_pdf_caption: qr_pdf_caption,
  qr_ical_caption: qr_ical_caption,
)
"#,
        building_name = building_name_escaped,
        year = year,
        left_rows = left_rows_src,
        right_rows = right_rows_src,
        pdf_url = pdf_url,
        ical_url = ical_url,
        col_from = col_from,
        col_to = col_to,
        qr_pdf = qr_pdf,
        qr_ical = qr_ical,
        footer_created = footer_created,
        footer_as_of = footer_as_of,
    );

    if fs::write(tmp_dir.join("wrapper.typ"), wrapper_src.as_bytes())
        .await
        .is_err()
    {
        let _ = fs::remove_dir_all(&tmp_dir).await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to write Typst source",
        )
            .into_response();
    }

    // Run typst compile with a timeout; --font-path makes the Barlow TTFs
    // spooled above available to the document (no system font lookup).
    let compile = Command::new("typst")
        .arg("compile")
        .arg("--font-path")
        .arg(".")
        .arg("wrapper.typ")
        .arg("out.pdf")
        .current_dir(&tmp_dir)
        .output();

    let output = match timeout(Duration::from_secs(20), compile).await {
        Ok(Ok(out)) => out,
        Ok(Err(_)) => {
            let _ = fs::remove_dir_all(&tmp_dir).await;
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to execute typst").into_response();
        }
        Err(_) => {
            let _ = fs::remove_dir_all(&tmp_dir).await;
            return (StatusCode::GATEWAY_TIMEOUT, "Typst compile timed out").into_response();
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let wrapper = tmp_dir.join("wrapper.typ");
        let template = tmp_dir.join("kehrwoche.typ");
        let pdf_out = tmp_dir.join("out.pdf");
        tracing::error!(
            status = ?output.status,
            %stderr,
            %stdout,
            tmp_dir = %tmp_dir.display(),
            wrapper = %wrapper.display(),
            template = %template.display(),
            pdf_out = %pdf_out.display(),
            "Typst compile failed; preserving temp files for inspection"
        );
        return (StatusCode::INTERNAL_SERVER_ERROR, "Typst compile failed").into_response();
    }

    // Read PDF bytes
    let pdf_path = tmp_dir.join("out.pdf");
    let pdf_bytes = match fs::read(&pdf_path).await {
        Ok(b) => b,
        Err(_) => {
            let _ = fs::remove_dir_all(&tmp_dir).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "PDF not found after compile",
            )
                .into_response();
        }
    };

    // Cleanup temp dir
    let _ = fs::remove_dir_all(&tmp_dir).await;

    // Build response with headers
    let safe_building = sanitize_filename(&building.name);
    let filename = format!("Kehrwoche-{}-{}.pdf", safe_building, year);
    let cd_val = format!("inline; filename=\"{}\"", filename);
    let cd = HeaderValue::from_str(&cd_val).unwrap_or_else(|_| HeaderValue::from_static("inline"));

    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/pdf"),
            ),
            (header::CONTENT_DISPOSITION, cd),
        ],
        pdf_bytes,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn week(year: i32, iso_week: u32) -> WeekAssignment {
        let start = NaiveDate::from_isoywd_opt(year, iso_week, chrono::Weekday::Mon)
            .expect("valid ISO date");
        WeekAssignment {
            year,
            iso_week,
            start,
            end: start + chrono::Duration::days(6),
            assignee_id: None,
            assignee_name: None,
            assignee_email: None,
            delegated: false,
        }
    }

    fn y2025() -> Vec<WeekAssignment> {
        (1..=52).map(|w| week(2025, w)).collect()
    }

    fn y2026() -> Vec<WeekAssignment> {
        (1..=53).map(|w| week(2026, w)).collect()
    }

    fn y2027() -> Vec<WeekAssignment> {
        (1..=52).map(|w| week(2027, w)).collect()
    }

    fn y2028() -> Vec<WeekAssignment> {
        (1..=52).map(|w| week(2028, w)).collect()
    }

    #[test]
    fn even_year_balances_with_grey_reference_rows() {
        let current = y2027(); // 52 weeks
        let prev = y2026(); // 53 weeks, last is week 53
        let next = y2028();
        let (left, right) = balanced_columns(&prev, &current, &next);

        // Both columns have the same number of rows: one grey row on each
        // side, 26 current weeks each way.
        assert_eq!(left.len(), 27);
        assert_eq!(right.len(), 27);

        assert_eq!(left[0].iso_week, 53);
        assert_eq!(left[0].year, 2026);
        assert_eq!(left[1].iso_week, 1);
        assert_eq!(left[1].year, 2027);
        assert_eq!(left[26].iso_week, 26);
        assert_eq!(right[0].iso_week, 27);
        assert_eq!(right[25].iso_week, 52);
        assert_eq!(right[26].iso_week, 1);
        assert_eq!(right[26].year, 2028);
    }

    #[test]
    fn odd_year_balances_with_grey_rows() {
        let prev = y2025();
        let current = y2026(); // 53 weeks
        let next = y2027();
        let (left, right) = balanced_columns(&prev, &current, &next);

        // Both columns have the same number of rows.
        assert_eq!(left.len(), 28);
        assert_eq!(right.len(), 28);

        // Left column: last week of the previous year, then weeks 1..=27.
        assert_eq!(left[0].iso_week, 52);
        assert_eq!(left[0].year, 2025);
        assert_eq!(left[1].iso_week, 1);
        assert_eq!(left[1].year, 2026);
        assert_eq!(left[27].iso_week, 27);

        // Right column: weeks 28..=53, then the first two weeks of next year.
        assert_eq!(right[0].iso_week, 28);
        assert_eq!(right.len(), 28);
        assert_eq!(right[25].iso_week, 53);
        assert_eq!(right[26].iso_week, 1);
        assert_eq!(right[26].year, 2027);
        assert_eq!(right[27].iso_week, 2);
        assert_eq!(right[27].year, 2027);
    }

    #[test]
    fn every_current_year_week_appears_exactly_once() {
        let prev = y2025();
        let current = y2026();
        let next = y2027();
        let (left, right) = balanced_columns(&prev, &current, &next);
        let all: Vec<&WeekAssignment> = left.into_iter().chain(right).collect();
        let current_rows: Vec<u32> = all
            .iter()
            .filter(|w| w.year == 2026)
            .map(|w| w.iso_week)
            .collect();
        assert_eq!(current_rows, (1..=53).collect::<Vec<u32>>());
    }

    #[test]
    fn rows_source_marks_cross_year_rows_as_informational() {
        let ui = Ui::for_lang(Lang::De);
        let normal = week(2026, 5);
        let grey = week(2027, 1);
        let src = rows_source(2026, &[&normal, &grey], ui);
        assert!(src.contains("week: 5") && src.contains("info: false"));
        assert!(src.contains("week: 1") && src.contains("info: true"));
    }

    #[test]
    fn rows_source_formats_dates_per_language() {
        // ISO week 5 of 2026 starts Monday 2026-01-26.
        let w = week(2026, 5);
        let de = rows_source(2026, &[&w], Ui::for_lang(Lang::De));
        let en = rows_source(2026, &[&w], Ui::for_lang(Lang::En));
        assert!(de.contains("26.01.26"), "{de}");
        assert!(en.contains("2026-01-26"), "{en}");
    }

    #[test]
    fn pdf_url_is_built_from_public_url_and_slug() {
        assert_eq!(
            pdf_url_for(Some("https://kehrkraft.uhlig.it"), "abc_123", 2027),
            "https://kehrkraft.uhlig.it/p/abc_123?year=2027"
        );
        assert_eq!(pdf_url_for(None, "abc_123", 2027), "");
    }

    #[test]
    fn resolve_year_defaults_and_validates() {
        assert_eq!(resolve_year(None), Ok(Local::now().year()));
        assert_eq!(resolve_year(Some(2027)), Ok(2027));
        assert_eq!(resolve_year(Some(1969)), Err("Invalid year"));
        assert_eq!(resolve_year(Some(10000)), Err("Invalid year"));
    }

    #[test]
    fn ical_url_is_built_from_public_url_and_slug() {
        assert_eq!(
            ical_url_for(Some("https://kehrkraft.uhlig.it"), "abc_123"),
            "https://kehrkraft.uhlig.it/p/abc_123/kehrwoche.ics"
        );
        assert_eq!(ical_url_for(None, "abc_123"), "");
    }
}
