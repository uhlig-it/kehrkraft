//! Integration test for the public PDF endpoint (Milestone 6).
//!
//! Boots the real router in-process on an ephemeral port, creates a plan in an
//! in-memory database, and fetches the PDF over HTTP. Skipped when the `typst`
//! CLI is not installed.

use kehrkraft::app;
use kehrkraft::db::{migrate, queries};
use std::net::SocketAddr;
use tokio::net::TcpListener;

fn typst_available() -> bool {
    match std::process::Command::new("typst")
        .arg("--version")
        .output()
    {
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

/// Start the app on 127.0.0.1 with a random port; returns the base URL.
/// The returned pool must be kept alive so the in-memory DB persists.
async fn start_app() -> (String, sqlx::SqlitePool) {
    start_app_with(None).await
}

async fn start_app_with(public_url: Option<String>) -> (String, sqlx::SqlitePool) {
    // reqwest (rustls-no-provider) needs a crypto provider before any client
    // can be built; idempotent.
    kehrkraft::backup::init_rustls_crypto();

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("connect in-memory db");
    migrate(&pool).await.expect("migrate");

    let app = app::build_router(
        pool.clone(),
        Some(("admin".to_string(), "secret".to_string())),
        false,
        public_url,
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");

    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .expect("serve");
    });

    (format!("http://{}", addr), pool)
}

#[tokio::test]
async fn public_pdf_returns_valid_pdf() {
    if !typst_available() {
        eprintln!("typst not installed; skipping PDF response test");
        return;
    }

    let (base_url, _pool) = start_app().await;

    let plan = queries::create_building(&_pool, "Test Plan", "", "Alice", "alice@example.com")
        .await
        .expect("create building");

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/p/{}/kehrwoche.pdf", base_url, plan.secret_slug))
        .send()
        .await
        .expect("fetch pdf");

    assert_eq!(resp.status(), reqwest::StatusCode::OK, "expected 200");
    assert_eq!(
        resp.headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/pdf"),
        "expected application/pdf content type"
    );
    let cd = resp
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .expect("content-disposition header");
    assert!(
        cd.contains("inline"),
        "expected inline disposition, got {cd:?}"
    );
    assert_eq!(
        resp.headers()
            .get("x-frame-options")
            .and_then(|v| v.to_str().ok()),
        Some("SAMEORIGIN"),
        "the PDF must be embeddable by the same-origin plan page"
    );

    let body = resp.bytes().await.expect("read body");
    assert!(!body.is_empty(), "expected non-empty PDF body");
    assert!(
        body.starts_with(b"%PDF-"),
        "expected PDF magic header, got {:?}",
        &body[..body.len().min(8)]
    );
}

#[tokio::test]
async fn public_pdf_with_public_url_compiles_with_qr_code() {
    if !typst_available() {
        eprintln!("typst not installed; skipping PDF response test");
        return;
    }

    let base_url = "https://kehrkraft.uhlig.it".to_string();
    let (app_base, _pool) = start_app_with(Some(base_url)).await;

    let plan = queries::create_building(&_pool, "Test Plan", "", "Alice", "alice@example.com")
        .await
        .expect("create building");

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/p/{}/kehrwoche.pdf", app_base, plan.secret_slug))
        .send()
        .await
        .expect("fetch pdf");

    assert_eq!(resp.status(), reqwest::StatusCode::OK, "expected 200");
    let body = resp.bytes().await.expect("read body");
    assert!(
        body.starts_with(b"%PDF-"),
        "expected PDF with QR code to compile, got {:?}",
        &body[..body.len().min(8)]
    );
}

#[tokio::test]
async fn public_plan_page_wraps_pdf_with_year_navigation() {
    let (base_url, pool) = start_app().await;
    let plan = queries::create_building(&pool, "Test Plan", "", "Alice", "alice@example.com")
        .await
        .expect("create building");
    let client = reqwest::Client::new();

    let resp = client
        .get(format!("{}/p/{}?year=2027", base_url, plan.secret_slug))
        .send()
        .await
        .expect("fetch plan page");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert!(
        resp.headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.starts_with("text/html")),
        "expected an HTML page"
    );
    assert_eq!(
        resp.headers()
            .get("x-frame-options")
            .and_then(|v| v.to_str().ok()),
        Some("DENY"),
        "the wrapper page itself must not be framed"
    );
    let body = resp.text().await.expect("read plan page body");
    assert!(body.contains("Test Plan"), "building name shown");
    assert!(body.contains("2027"), "requested year shown");
    assert!(
        body.contains("← 2026"),
        "previous-year button, got {body:?}"
    );
    assert!(body.contains("2028 →"), "next-year button, got {body:?}");
    assert!(
        body.contains("/kehrwoche.pdf?year=2027"),
        "embedded PDF points at the requested year"
    );

    // The current-year button is shown only when another year is displayed.
    let current_year = chrono::Local::now().format("%Y").to_string();
    let has_current_label = |html: &str| html.contains(" (aktuell)") || html.contains(" (current)");
    assert_eq!(
        has_current_label(&body),
        current_year != "2027",
        "current-year button visibility for 2027"
    );

    // Without a `year` parameter the page defaults to the current year and
    // therefore hides the current-year button.
    let resp = client
        .get(format!("{}/p/{}", base_url, plan.secret_slug))
        .send()
        .await
        .expect("fetch default plan page");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let body = resp.text().await.expect("read default plan page body");
    assert!(body.contains(&format!("/kehrwoche.pdf?year={current_year}")));
    assert!(!has_current_label(&body), "current year is already shown");
}

#[tokio::test]
async fn unknown_slug_returns_404() {
    let (base_url, _pool) = start_app().await;

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/p/does-not-exist/kehrwoche.pdf", base_url))
        .send()
        .await
        .expect("fetch pdf");

    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn healthz_returns_ok() {
    let (base_url, _pool) = start_app().await;
    let resp = reqwest::get(format!("{base_url}/healthz"))
        .await
        .expect("fetch healthz");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert_eq!(resp.text().await.expect("body"), "ok");
}
