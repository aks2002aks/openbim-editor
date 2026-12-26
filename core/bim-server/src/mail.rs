//! Sending an email through the organisation's own mailbox, over SMTP.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mailbox {
    pub host: String,
    pub port: u16,
    /// "tls" from the first byte (port 465), "starttls" (587), or "none", only to this same machine.
    pub security: String,
    /// The address mail is sent from.
    pub address: String,
    /// The name to sign in with; the address, where it is left empty.
    #[serde(default)]
    pub username: String,
    /// The password: locked where it is kept, plain only on its way to `send`.
    #[serde(default)]
    pub password: String,
}

enum Wire {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}
impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Wire::Plain(s) => s.read(buf),
            Wire::Tls(s) => s.read(buf),
        }
    }
}
impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Wire::Plain(s) => s.write(buf),
            Wire::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Wire::Plain(s) => s.flush(),
            Wire::Tls(s) => s.flush(),
        }
    }
}

/// An address this server will write to: one `@`, a plain name before it and a domain after. Lower case.
pub fn address(given: &str) -> Option<String> {
    let a = given.trim().to_ascii_lowercase();
    let (name, host) = a.split_once('@')?;
    let name_ok = (1..=64).contains(&name.len()) && !name.starts_with('.') && !name.ends_with('.') && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._%+-'".contains(&b));
    (name_ok && domain(host).is_some_and(|d| d == host)).then_some(a)
}

/// A domain such as `easykey.com`, from what was typed: `@easykey.com` will do. Lower case.
pub fn domain(given: &str) -> Option<String> {
    let d = given.trim().trim_start_matches('@').to_ascii_lowercase();
    let labels: Vec<&str> = d.split('.').collect();
    let ok = d.len() <= 253 && labels.len() >= 2 && labels.iter().all(|l| (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    ok.then_some(d)
}

/// Text for a header line: on one line, and in the mail form of Unicode where it is not plain.
fn header(text: &str) -> String {
    let one: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(120).collect();
    if one.is_ascii() && !one.contains(['"', '<', '>', '=', '?', ',', ';', ':', '(', ')', '@', '\\']) { one } else { format!("=?UTF-8?B?{}?=", B64.encode(one)) }
}

struct Talk {
    wire: BufReader<Wire>,
}

impl Talk {
    /// One answer of the mail server: its number and what it says. An answer may run over several lines.
    fn hear(&mut self) -> Result<(u16, String), String> {
        let mut all = String::new();
        loop {
            let mut line = String::new();
            // A line of an answer is short; more than this is not a mail server.
            let n = (&mut self.wire).take(4096).read_line(&mut line).map_err(|e| format!("The mail server stopped answering: {e}."))?;
            if n == 0 || all.len() > 65_536 {
                return Err("The mail server closed the connection.".into());
            }
            let code: u16 = line.get(..3).and_then(|c| c.parse().ok()).ok_or("What answered is not a mail server. Check the server's name and port.")?;
            all += line.get(4..).unwrap_or("").trim_end();
            if line.as_bytes().get(3) != Some(&b'-') {
                return Ok((code, all));
            }
            all.push('\n');
        }
    }

    fn say(&mut self, line: &str, wanted: u16, what: &str) -> Result<String, String> {
        self.wire.get_mut().write_all(format!("{line}\r\n").as_bytes()).and_then(|()| self.wire.get_mut().flush()).map_err(|e| format!("The mail server could not be written to: {e}."))?;
        let (code, text) = self.hear()?;
        if code / 100 == wanted / 100 && (wanted != 334 || code == 334) { Ok(text) } else { Err(format!("The mail server refused {what}: {code} {}", text.lines().next().unwrap_or(""))) }
    }
}

fn tls(host: &str, stream: TcpStream) -> Result<Wire, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| "The mail server's name is not valid.")?;
    let connection = rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    Ok(Wire::Tls(Box::new(rustls::StreamOwned::new(connection, stream))))
}

/// Send one plain-text email. The error says, in words an administrator can act on, what went wrong.
pub fn send(from: &Mailbox, sender: &str, to: &str, subject: &str, text: &str) -> Result<(), String> {
    let to = address(to).ok_or("That is not an email address.")?;
    let sender_address = address(&from.address).ok_or("The no-reply address is not an email address.")?;
    let addresses: Vec<_> = (from.host.as_str(), from.port).to_socket_addrs().map_err(|_| format!("There is no mail server called {}.", from.host))?.collect();
    if from.security == "none" && !addresses.iter().all(|a| a.ip().is_loopback()) {
        return Err("Mail can only be sent unencrypted to a mail server on this same machine. Choose TLS or STARTTLS.".into());
    }
    let stream = addresses
        .iter()
        .find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(10)).ok())
        .ok_or_else(|| format!("{} did not answer on port {}. Check the name and port, and that this machine may send mail.", from.host, from.port))?;
    let limit = Some(Duration::from_secs(20));
    stream.set_read_timeout(limit).and_then(|()| stream.set_write_timeout(limit)).map_err(|e| e.to_string())?;
    let direct = from.security == "tls";
    let mut talk = Talk { wire: BufReader::new(if direct { tls(&from.host, stream)? } else { Wire::Plain(stream) }) };
    let (code, text0) = talk.hear()?;
    if code != 220 {
        return Err(format!("The mail server is not taking mail: {code} {text0}"));
    }
    let me = sender_address.split('@').nth(1).unwrap_or("localhost").to_string();
    let mut offers = talk.say(&format!("EHLO {me}"), 250, "the greeting")?;
    if from.security == "starttls" {
        talk.say("STARTTLS", 220, "to encrypt the connection")?;
        // Anything already sent before the encryption began did not come from the server we are about to check.
        if !talk.wire.buffer().is_empty() {
            return Err("The mail server sent something it should not have before encrypting.".into());
        }
        let Wire::Plain(stream) = talk.wire.into_inner() else { return Err("The connection is already encrypted.".into()) };
        talk = Talk { wire: BufReader::new(tls(&from.host, stream)?) };
        offers = talk.say(&format!("EHLO {me}"), 250, "the greeting")?;
    }
    let user = if from.username.is_empty() { &from.address } else { &from.username };
    if !from.password.is_empty() {
        let refused = |e: String| format!("{e}. Check the address and password. Google and Microsoft mailboxes usually need an app password made for this, not the everyday one.");
        let ways = offers.lines().find(|l| l.to_ascii_uppercase().starts_with("AUTH")).unwrap_or("").to_ascii_uppercase();
        if ways.contains("LOGIN") && !ways.contains("PLAIN") {
            talk.say("AUTH LOGIN", 334, "to sign in").map_err(refused)?;
            talk.say(&B64.encode(user), 334, "the user name").map_err(refused)?;
            talk.say(&B64.encode(&from.password), 235, "the password").map_err(refused)?;
        } else {
            talk.say(&format!("AUTH PLAIN {}", B64.encode(format!("\0{user}\0{}", from.password))), 235, "the user name and password").map_err(refused)?;
        }
    }
    talk.say(&format!("MAIL FROM:<{sender_address}>"), 250, "the no-reply address")?;
    talk.say(&format!("RCPT TO:<{to}>"), 250, &format!("to write to {to}"))?;
    talk.say("DATA", 354, "the message")?;
    let body: String = B64.encode(text.replace('\n', "\r\n")).as_bytes().chunks(76).map(|c| String::from_utf8_lossy(c).into_owned() + "\r\n").collect();
    let message = format!(
        "From: {} <{sender_address}>\r\nTo: <{to}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{}@{me}>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\nAuto-Submitted: auto-generated\r\n\r\n{body}.",
        header(sender),
        header(subject),
        // The mail form of the date differs from the web's only in how it names the zone.
        httpdate::fmt_http_date(SystemTime::now()).replace("GMT", "+0000"),
        crate::secret::id(),
    );
    talk.say(&message, 250, "the message")?;
    let _ = talk.say("QUIT", 221, "to finish");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_addresses_and_domains_are_taken() {
        assert_eq!(address(" Asha.K@EasyKey.com ").as_deref(), Some("asha.k@easykey.com"));
        for bad in ["", "asha", "a@b", "a@b.com\r\nBcc: x@y.com", "a b@c.com", "a@b@c.com", "<a@b.com>", "a@-b.com", "..@b.com"] {
            assert!(address(bad).is_none(), "{bad:?}");
        }
        assert_eq!(domain("@SSG.com").as_deref(), Some("ssg.com"));
        assert!(domain("com").is_none() && domain("a..com").is_none() && domain("a/b.com").is_none());
        assert_eq!(header("Plain name"), "Plain name");
        assert!(!header("a\r\nBcc: x").contains('\n') && header("Büro").starts_with("=?UTF-8?B?"));
    }

    #[test]
    fn mail_is_never_sent_open_to_another_machine() {
        let m = Mailbox { host: "192.0.2.1".into(), port: 25, security: "none".into(), address: "no-reply@easykey.com".into(), username: String::new(), password: "x".into() };
        assert!(send(&m, "S", "a@easykey.com", "s", "t").unwrap_err().contains("unencrypted"));
    }
}
