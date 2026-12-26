//! Start the server:
//!
//!   npm run server
//!   HOST=127.0.0.1 PORT=5187 DATA=server/data/organisation PAGES=dist bim-server
//!
//! It listens on this machine alone unless HOST says otherwise. Put it behind HTTPS before other machines use
//! it: see docs/organisation-server.md. BIM_SECRET, if set, is what locks the mailbox password instead of a key
//! file beside the data. TRUST_PROXY=1 says a proxy in front adds X-Forwarded-For.
//!
//! `bim-server --recover` starts it and prints a sign-in code for the administrator, for when email fails.

use bim_server::{app::App, web::Web};
use std::sync::Arc;
use std::time::Duration;

fn main() {
    let env = |name: &str, fallback: &str| std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| fallback.to_string());
    let stop = |why: String| -> ! {
        eprintln!("{why}");
        std::process::exit(1)
    };
    let (host, port) = (env("HOST", "127.0.0.1"), env("PORT", "5187"));
    let port: u16 = port.parse().unwrap_or_else(|_| stop(format!("PORT is not a port: {port}")));
    let pages = std::path::PathBuf::from(env("PAGES", "dist"));
    let pages = pages.join("index.html").is_file().then_some(pages);
    if pages.is_none() {
        eprintln!("The editor has not been built, so only the server's own addresses answer. Run: npm run build");
    }
    let local = format!("http://localhost:{port}");
    let app = match App::open(env("DATA", "server/data/organisation"), std::env::var("BIM_SECRET").ok().as_deref(), local.clone()) {
        Ok(app) => Arc::new(app),
        Err(e) => stop(format!("The server's data could not be opened: {e}")),
    };
    let server = match tiny_http::Server::http((host.as_str(), port)) {
        Ok(server) => Arc::new(server),
        Err(e) => stop(format!("The server could not start on {host}:{port}: {e}")),
    };
    let web = Web::new(Arc::clone(&app), pages, host, port, env("TRUST_PROXY", "") == "1");
    let (fresh, mcp) = app.read(|d| (d.setup.is_none(), d.mcp.clone()));
    if let Err(e) = web.place_mcp(mcp.enabled, mcp.port) {
        eprintln!("The MCP server has no port of its own: {}", e.1);
    }
    if fresh {
        println!("OpenBIM Editor is ready to be set up. Open this link:\n\n  {local}/?setup={}\n\nOn another machine, use this server's own address in place of {local}.", app.setup_code);
    } else {
        println!("OpenBIM Editor is running at {}", app.url());
    }
    if std::env::args().any(|a| a == "--recover") {
        match app.recover() {
            Some((email, code)) => println!("Sign in as {email} with the code {code} within 10 minutes. Do not press Send code first: type the email, then \"I have a code\"."),
            None => println!("There is no administrator to sign in: this server is not set up for an organisation."),
        }
    }
    let tending = Arc::clone(&app);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        tending.tend();
    });
    web.serve(server);
}
