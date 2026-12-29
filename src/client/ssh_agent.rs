//! Offers the local login's SSH agent to a session that may have outlived the login it started in.

use std::path::Path;
use std::time::Duration;

use crate::api::client::{parse_response_value, ApiClient, ApiClientError};
use crate::api::schema::{Method, Request, ServerSshAgentAdoptParams};

const TIMEOUT: Duration = Duration::from_millis(500);

/// Runs in the background so a slow server or agent cannot delay attaching.
pub(super) fn offer_to_local_session() {
    let Some(path) = std::env::var("SSH_AUTH_SOCK")
        .ok()
        .filter(|path| !path.is_empty())
    else {
        return;
    };
    // A client inside one of this session's panes only knows the session's own address.
    if Path::new(&path) == crate::platform::ssh_agent::socket_path() {
        return;
    }
    let spawned = crate::thread_spawn::spawn_named("herdr-ssh-agent", move || {
        // Servers without this method reject it, which leaves their agent as it was.
        if let Err(error) = offer(&ApiClient::local(), path) {
            tracing::debug!(%error, "session did not adopt the local SSH agent");
        }
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not offer the local SSH agent to the session");
    }
}

fn offer(client: &ApiClient, socket_path: String) -> Result<(), ApiClientError> {
    let request = Request {
        id: "client:ssh-agent".into(),
        method: Method::ServerSshAgentAdopt(ServerSshAgentAdoptParams { socket_path }),
    };
    parse_response_value(client.request_value_with_timeout(&request, TIMEOUT)?).map(|_| ())
}
