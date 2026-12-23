//! An email over a real connection, to a mail server that only follows a
//! script (E15-1).

#![allow(clippy::unwrap_used)]

use ceiba_email::application::ports::{MailError, Mailer as _};
use ceiba_email::domain::Message;
use ceiba_smtp::SmtpMailer;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// Answers one connection as a mail server, except to the recipient: that
/// is `to_recipient`. It returns what it was told.
async fn server(to_recipient: &'static str) -> (u16, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let told = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        stream.write_all(b"220 ready\r\n").await.unwrap();
        let mut told = Vec::new();
        let mut in_data = false;
        let mut line = String::new();
        while stream.read_line(&mut line).await.is_ok_and(|read| read > 0) {
            let text = line.trim_end().to_owned();
            line.clear();
            let answer = match text.split([' ', ':']).next().unwrap() {
                "." if in_data => {
                    in_data = false;
                    "250 queued"
                }
                _ if in_data => "",
                "EHLO" => "250 mail.example.com",
                "RCPT" => to_recipient,
                "DATA" => {
                    in_data = true;
                    "354 go on"
                }
                "QUIT" => "221 bye",
                _ => "250 ok",
            };
            told.push(text);
            if !answer.is_empty() {
                let answer = format!("{answer}\r\n");
                if stream.write_all(answer.as_bytes()).await.is_err() {
                    break;
                }
            }
        }
        told
    });
    (port, told)
}

fn mailer(port: u16) -> SmtpMailer {
    let url = format!("smtp://127.0.0.1:{port}?tls=none");
    SmtpMailer::new(&url, "Ceiba <ceiba@example.com>").unwrap()
}

fn message() -> Message {
    Message {
        to: "luis@example.com".to_owned(),
        subject: "Prueba\r\nBcc: todos@example.com".to_owned(),
        body: "Hola\n.\nAdios\n".to_owned(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_email_is_delivered_whole_to_one_person() {
    let (port, told) = server("250 ok").await;
    assert_eq!(mailer(port).send(&message()).await, Ok(()));
    let told = told.await.unwrap();
    assert_eq!(told[0], "EHLO example.com");
    let has = |wanted: &str| told.iter().any(|line| line == wanted);
    assert!(has("Auto-Submitted: auto-generated"), "{told:?}");
    assert!(has("To: luis@example.com"), "{told:?}");
    assert!(has("From: Ceiba <ceiba@example.com>"), "{told:?}");
    // Neither the subject adds a header nor the body ends too soon.
    assert!(!told.iter().any(|line| line.starts_with("Bcc")), "{told:?}");
    let recipients = told.iter().filter(|line| line.starts_with("RCPT"));
    assert_eq!(recipients.count(), 1);
    assert!(has("..") && has("Adios"), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn tells_what_is_about_the_email_from_what_is_not() {
    for (answer, about_it) in [
        ("550 5.1.1 <luis@example.com>: unknown", true),
        ("451 try later", false),
        ("530 authentication required", false),
    ] {
        let (port, told) = server(answer).await;
        let why = match mailer(port).send(&message()).await {
            Err(MailError::Refused(why)) if about_it => why,
            Err(MailError::Unavailable(why)) if !about_it => why,
            other => panic!("{answer}: {other:?}"),
        };
        assert_eq!(why, format!("it answered {}", &answer[..3]));
        told.await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_is_not_there_is_tried_later() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let answer = mailer(port).send(&message()).await;
    let expected = MailError::Unavailable("the connection failed".to_owned());
    assert_eq!(answer, Err(expected));
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_sent_without_encryption_unless_said() {
    let (port, told) = server("250 ok").await;
    let url = format!("smtp://127.0.0.1:{port}");
    let mailer = SmtpMailer::new(&url, "ceiba@example.com").unwrap();
    assert!(matches!(
        mailer.send(&message()).await,
        Err(MailError::Unavailable(_))
    ));
    drop(mailer);
    let told = told.await.unwrap();
    assert!(!told.iter().any(|line| line.starts_with("RCPT")));
}
