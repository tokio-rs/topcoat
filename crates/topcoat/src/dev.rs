#[cfg(feature = "serve")]
use std::net::SocketAddr;
use std::sync::LazyLock;

#[cfg(feature = "serve")]
use futures_util::SinkExt;
#[cfg(feature = "serve")]
use tokio_tungstenite::tungstenite::Message;

use crate::{
    Result,
    context::Cx,
    view::{View, component, view},
};

/// The environment variable `topcoat dev` sets to the dev server's URL.
const DEV_URL_ENV: &str = "TOPCOAT_DEV_URL";

/// The URL of the dev server's page update script, or `None` when the app is
/// not running under `topcoat dev`.
///
/// The environment is read once. Reading a variable takes a lock that every
/// thread of the process shares, so pages must not do it on each render.
static SCRIPT_SRC: LazyLock<Option<String>> = LazyLock::new(|| {
    std::env::var(DEV_URL_ENV)
        .ok()
        .map(|base| format!("{base}/dev.js"))
});

/// Notifies the dev server that the application is ready to serve requests.
///
/// Pass the listener's TCP address when available. Does nothing unless
/// `TOPCOAT_DEV_URL` is set by `topcoat dev`.
#[cfg(feature = "serve")]
pub async fn notify_ready(addr: Option<SocketAddr>) {
    let Ok(base) = std::env::var(DEV_URL_ENV) else {
        return;
    };

    let ws_url = http_to_ws(&base) + "/ws";

    let Ok((mut ws, _)) = tokio_tungstenite::connect_async(&ws_url).await else {
        eprintln!("topcoat dev: failed to connect to {ws_url}");
        return;
    };

    let text = match addr {
        Some(addr) => format!("ready {addr}"),
        None => "ready".to_owned(),
    };

    let _ = ws.send(Message::Text(text.into())).await;
    let _ = ws.close(None).await;
}

#[cfg(feature = "serve")]
fn http_to_ws(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        format!("ws://{rest}")
    } else if let Some(rest) = url.strip_prefix("https://") {
        format!("wss://{rest}")
    } else {
        url.to_string()
    }
}

/// Adds automatic page updates while running under `topcoat dev`.
///
/// The script updates the page after a successful rebuild. Matching elements
/// keep their form state. Runtime signals keep their values when their
/// identities still match. Moving signal or component calls can reset them.
///
/// Changes to scripts, the base URL, or the doctype trigger a full reload.
/// Reload manually to reset form state and signal values to their defaults.
///
/// A small floating status indicator shows rebuilds and failures. Pass
/// `status_indicator: false` to hide it while keeping live updates.
///
/// Renders nothing when the app is not running under `topcoat dev`.
#[component]
pub async fn script(cx: &Cx, #[default(true)] status_indicator: bool) -> Result<impl View> {
    let src = SCRIPT_SRC.as_deref();
    // Read by dev.js; only rendered when the indicator is disabled.
    let indicator_off = (!status_indicator).then_some("false");

    Ok(view! {
        if let Some(src) = src {
            <script src=(src) data-status-indicator=(indicator_off)></script>
        }
    })
}
