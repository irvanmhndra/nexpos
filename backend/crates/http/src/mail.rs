//! Outgoing email over plain SMTP, so any provider works (Brevo, Amazon SES,
//! Resend, Mailgun, or an own mail server) by changing `SMTP_*` only.
//!
//! Without SMTP settings, emails are written to the log instead, so every flow
//! that sends mail can be used locally without an account anywhere.

use std::sync::{Arc, Mutex};

use anyhow::Context;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart},
    transport::smtp::authentication::Credentials,
};

/// One email, already rendered.
#[derive(Clone, Debug)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
}

/// `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `MAIL_FROM`.
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    /// `Name <address>` or a bare address.
    pub from: String,
}

#[derive(Clone, Default)]
pub enum Mailer {
    /// No SMTP configured: emails go to the log.
    #[default]
    Log,
    /// Tests: emails are kept in memory to be read back.
    Memory(Arc<Mutex<Vec<Email>>>),
    Smtp(Arc<Smtp>),
}

pub struct Smtp {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    /// Port 465 uses TLS from the start, 587 upgrades with STARTTLS, and any
    /// other port (a local catcher such as Mailpit on 1025) is plain.
    pub fn smtp(config: SmtpConfig) -> anyhow::Result<Self> {
        let from = config
            .from
            .parse()
            .context("MAIL_FROM is not a valid address")?;
        let builder = match config.port {
            465 => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?,
            587 => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?,
            _ => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
        }
        .port(config.port);
        let builder = if config.username.is_empty() {
            builder
        } else {
            builder.credentials(Credentials::new(config.username, config.password))
        };
        Ok(Self::Smtp(Arc::new(Smtp {
            transport: builder.build(),
            from,
        })))
    }

    /// A mailer for tests, and the list it writes to.
    pub fn memory() -> (Self, Arc<Mutex<Vec<Email>>>) {
        let outbox = Arc::new(Mutex::new(Vec::new()));
        (Self::Memory(outbox.clone()), outbox)
    }

    /// Sends in the background: a slow or failing mail server never slows or
    /// fails the request, and response times don't reveal whether mail went out.
    pub fn send(&self, email: Email) {
        match self {
            Self::Log => tracing::info!(
                to = %email.to,
                subject = %email.subject,
                body = %email.text,
                "SMTP is not configured; email not sent"
            ),
            Self::Memory(outbox) => outbox.lock().expect("outbox lock").push(email),
            Self::Smtp(smtp) => {
                let (transport, from) = (smtp.transport.clone(), smtp.from.clone());
                tokio::spawn(async move {
                    let subject = email.subject.clone();
                    let result = async {
                        let message = Message::builder()
                            .from(from)
                            .to(email.to.parse().context("invalid recipient")?)
                            .subject(email.subject)
                            .multipart(MultiPart::alternative_plain_html(email.text, email.html))?;
                        transport.send(message).await?;
                        anyhow::Ok(())
                    }
                    .await;
                    if let Err(err) = result {
                        tracing::error!(error = ?err, %subject, "could not send email");
                    }
                });
            }
        }
    }
}

// ============== Templates ==============

pub fn password_reset(to: &str, name: &str, link: &str) -> Email {
    let text = format!(
        "Halo {name},\n\n\
         Kami menerima permintaan untuk mengatur ulang kata sandi akun NexPOS kamu. \
         Buka tautan ini untuk membuat kata sandi baru:\n\n{link}\n\n\
         Tautan ini berlaku 1 jam dan hanya bisa dipakai sekali.\n\n\
         Kalau kamu tidak memintanya, abaikan email ini. Kata sandimu tidak berubah."
    );
    let html = layout(&format!(
        "<p>Halo {name},</p>\
         <p>Kami menerima permintaan untuk mengatur ulang kata sandi akun NexPOS kamu.</p>\
         <p><a href=\"{link}\" style=\"display:inline-block;padding:10px 18px;background:#2563eb;\
         color:#fff;border-radius:6px;text-decoration:none\">Buat kata sandi baru</a></p>\
         <p>Tautan ini berlaku 1 jam dan hanya bisa dipakai sekali.</p>\
         <p style=\"color:#666\">Kalau kamu tidak memintanya, abaikan email ini. \
         Kata sandimu tidak berubah.</p>",
        name = escape(name),
        link = escape(link),
    ));
    Email {
        to: to.into(),
        subject: "Atur ulang kata sandi NexPOS".into(),
        text,
        html,
    }
}

pub fn password_changed(to: &str, name: &str) -> Email {
    let text = format!(
        "Halo {name},\n\n\
         Kata sandi akun NexPOS kamu baru saja diganti, dan semua perangkat lain \
         sudah dikeluarkan.\n\n\
         Kalau bukan kamu yang menggantinya, segera pakai \"Lupa Kata Sandi\" di \
         halaman masuk dan hubungi pemilik usaha."
    );
    let html = layout(&format!(
        "<p>Halo {name},</p>\
         <p>Kata sandi akun NexPOS kamu baru saja diganti, dan semua perangkat lain \
         sudah dikeluarkan.</p>\
         <p style=\"color:#666\">Kalau bukan kamu yang menggantinya, segera pakai \
         \"Lupa Kata Sandi\" di halaman masuk dan hubungi pemilik usaha.</p>",
        name = escape(name),
    ));
    Email {
        to: to.into(),
        subject: "Kata sandi NexPOS kamu sudah diganti".into(),
        text,
        html,
    }
}

pub fn welcome(to: &str, name: &str, app_url: &str) -> Email {
    let text = format!(
        "Halo {name},\n\n\
         Akun NexPOS kamu sudah siap. Mulai dengan menambahkan produk, lalu catat \
         penjualan pertamamu di kasir:\n\n{app_url}\n\n\
         Selamat berjualan!"
    );
    let html = layout(&format!(
        "<p>Halo {name},</p>\
         <p>Akun NexPOS kamu sudah siap. Mulai dengan menambahkan produk, lalu catat \
         penjualan pertamamu di kasir.</p>\
         <p><a href=\"{app_url}\">Buka NexPOS</a></p>\
         <p>Selamat berjualan!</p>",
        name = escape(name),
        app_url = escape(app_url),
    ));
    Email {
        to: to.into(),
        subject: "Selamat datang di NexPOS".into(),
        text,
        html,
    }
}

fn layout(body: &str) -> String {
    format!(
        "<!doctype html><html><body style=\"font-family:-apple-system,Segoe UI,Roboto,sans-serif;\
         font-size:15px;line-height:1.5;color:#111\"><div style=\"max-width:520px;margin:0 auto;\
         padding:24px\"><p style=\"font-weight:700;font-size:18px\">NexPOS</p>{body}</div></body></html>"
    )
}

/// User-supplied text (names) must not become markup.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
