use std::{
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Change, Request, ServerMessage, socket_path};

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("lost the connection to seitond: {0}")]
    Io(#[from] io::Error),
    #[error("unexpected message from seitond: {0}")]
    Json(#[from] serde_json::Error),
    /// `seitond` understood the request but couldn't do it.
    #[error("{0}")]
    Refused(String),
}

/// A simple client that waits for each reply.
pub struct Client {
    stream: BufReader<UnixStream>,
    last_id: u64,
}

impl Client {
    pub fn connect() -> io::Result<Self> {
        Ok(Self {
            stream: BufReader::new(UnixStream::connect(socket_path()?)?),
            last_id: 0,
        })
    }

    /// Changes announced while waiting for the reply are dropped, so use one
    /// client for [`Client::next_change`] and another for requests.
    pub fn call<T: DeserializeOwned>(&mut self, request: &Request) -> Result<T, ClientError> {
        self.call_raw(serde_json::to_value(request)?)
    }

    /// Like [`Client::call`], for a request that is already JSON.
    pub fn call_raw<T: DeserializeOwned>(&mut self, mut request: Value) -> Result<T, ClientError> {
        self.last_id += 1;
        request["id"] = self.last_id.into();
        let mut line = request.to_string();
        line.push('\n');
        self.stream.get_mut().write_all(line.as_bytes())?;
        loop {
            match self.receive()? {
                ServerMessage::Result { id, result } if id == self.last_id => {
                    return Ok(serde_json::from_value(result)?);
                }
                ServerMessage::Error { id, error } if id == self.last_id => {
                    return Err(ClientError::Refused(error));
                }
                _ => {}
            }
        }
    }

    /// Waits for the next change. Call [`Request::Subscribe`] first.
    pub fn next_change(&mut self) -> Result<Vec<Change>, ClientError> {
        loop {
            if let ServerMessage::Changed { changed } = self.receive()? {
                return Ok(changed);
            }
        }
    }

    fn receive(&mut self) -> Result<ServerMessage, ClientError> {
        let mut line = String::new();
        if self.stream.read_line(&mut line)? == 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        Ok(serde_json::from_str(&line)?)
    }
}
