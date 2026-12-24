use crate::service::Service;
use caliper_protocol::pipe::{serve, Server};
use caliper_protocol::{ActorKind, ApiError, Response};
use std::sync::Arc;
use std::time::Duration;

const STACK: usize = 512 * 1024;

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).stack_size(STACK).spawn(f);
}

/// Serves AI and CLI clients, one blocking thread per connection.
pub fn start(mut server: Server, service: Arc<Service>) {
    spawn("pipe", move || loop {
        match server.accept() {
            Ok(pipe) => {
                let service = service.clone();
                spawn("pipe-client", move || {
                    let _ = serve(pipe, |request| {
                        // Only the window speaks for the user. A second launch
                        // of the app may ask for that window, and the installer
                        // for the app to leave.
                        let trusted = matches!(request.actor.kind, ActorKind::Ai | ActorKind::Cli)
                            || matches!(request.method.as_str(), "open_app" | "quit");
                        let outcome = if trusted {
                            let key = request.key.as_deref();
                            service.handle(&request.method, request.params, &request.actor, key)
                        } else {
                            Err(ApiError::new("forbidden", "Clients cannot act as the user."))
                        };
                        Response::new(request.id, outcome)
                    });
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    });
}
