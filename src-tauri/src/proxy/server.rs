use std::sync::Arc;

use crate::proxy::{
    proxy_cors_preflight_handler, proxy_http_handler, sample_http_handler, ProxyServerState,
};

// The server runs under a supervisor loop: a suspended process can lose its listening
// sockets, after which every connect to the dead port fails — axum's accept loop never
// recovers on its own. Health checks (app resume, `fetch_preview_stream`) kick
// `ProxyRestartSignal` and the loop rebinds the SAME port, so stream URLs already
// handed to the player stay valid.
pub fn spawn(
    std_listener: std::net::TcpListener,
    proxy_port: u16,
    proxy_state: ProxyServerState,
    proxy_restart: Arc<tokio::sync::Notify>,
) {
    tauri::async_runtime::spawn(async move {
        let router = axum::Router::new()
            .route(
                "/:release_id/:track_position",
                axum::routing::get(proxy_http_handler).options(proxy_cors_preflight_handler),
            )
            // Beatport recommendation samples (static prefix wins over the dynamic
            // release route in matchit, so discovery paths are unaffected).
            .route(
                "/samples/:key",
                axum::routing::get(sample_http_handler).options(proxy_cors_preflight_handler),
            )
            .with_state(proxy_state);

        let mut initial_listener = Some(std_listener);
        loop {
            let std_listener = match initial_listener.take() {
                Some(l) => l,
                None => {
                    loop {
                        match std::net::TcpListener::bind(("127.0.0.1", proxy_port)) {
                            Ok(l) => break l,
                            Err(e) => {
                                log::warn!("Stream proxy rebind to port {proxy_port} failed: {e}; retrying");
                                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                            }
                        }
                    }
                }
            };

            if let Err(e) = std_listener.set_nonblocking(true) {
                log::error!("Failed to set proxy listener non-blocking: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                continue;
            }
            let listener = match tokio::net::TcpListener::from_std(std_listener) {
                Ok(l) => l,
                Err(e) => {
                    log::error!("Failed to convert proxy listener to tokio: {e}");
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    continue;
                }
            };

            // Deliberately NOT a graceful shutdown: that waits for in-flight
            // connections, and a stalled media stream would hold the rebind hostage
            // for as long as it hangs. Dropping the server frees the port at once —
            // safe here because a restart is only ever signalled after the socket
            // already stopped accepting, so anything in flight is doomed regardless.
            tokio::select! {
                result = axum::serve(listener, router.clone()) => {
                    match result {
                        Ok(()) => log::warn!(
                            "Stream proxy server exited; rebinding port {proxy_port}"
                        ),
                        Err(e) => log::error!(
                            "Stream proxy HTTP server error: {e}; rebinding port {proxy_port}"
                        ),
                    }
                }
                _ = proxy_restart.notified() => {
                    log::info!(
                        "Stream proxy restart requested; rebinding port {proxy_port}"
                    );
                }
            }
        }
    });
}
