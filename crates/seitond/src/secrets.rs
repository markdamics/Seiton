//! Account passwords, kept in the desktop's Secret Service.
//!
//! Each call connects anew: they are rare, and the service may have restarted.

use std::collections::HashMap;

use secret_service::{
    EncryptionType, Error,
    blocking::{Item, SecretService},
};

type Result<T> = std::result::Result<T, Error>;

/// Replaces the password if there already is one. Waits for the user if the
/// keyring has to be unlocked.
pub fn set_password(account: &str, password: &str) -> Result<()> {
    let service = SecretService::connect(EncryptionType::Dh)?;
    let collection = service.get_default_collection()?;
    collection.unlock()?;
    collection.create_item(
        &format!("Seiton: {account}"),
        attributes(account),
        password.as_bytes(),
        true,
        "text/plain",
    )?;
    Ok(())
}

/// Works without unlocking anything.
pub fn has_password(account: &str) -> Result<bool> {
    let service = SecretService::connect(EncryptionType::Dh)?;
    Ok(!find(&service, account)?.is_empty())
}

/// Waits for the user if the keyring has to be unlocked.
// Calendar and mail sync will be the first to need it.
#[cfg_attr(not(test), expect(dead_code))]
pub fn password(account: &str) -> Result<Option<String>> {
    let service = SecretService::connect(EncryptionType::Dh)?;
    let Some(item) = find(&service, account)?.pop() else {
        return Ok(None);
    };
    item.unlock()?;
    let secret = String::from_utf8(item.get_secret()?);
    secret
        .map(Some)
        .map_err(|_| Error::Crypto("the password is not text"))
}

pub fn delete_password(account: &str) -> Result<()> {
    let service = SecretService::connect(EncryptionType::Dh)?;
    for item in find(&service, account)? {
        item.unlock()?;
        item.delete()?;
    }
    Ok(())
}

fn find<'a>(service: &'a SecretService<'a>, account: &str) -> Result<Vec<Item<'a>>> {
    let mut found = service.search_items(attributes(account))?;
    found.unlocked.append(&mut found.locked);
    Ok(found.unlocked)
}

fn attributes(account: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "seiton"), ("account", account)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to the real keyring, and may ask to unlock it"]
    fn stores_replaces_and_deletes() {
        let account = "seiton-test@example.invalid";
        set_password(account, "first").unwrap();
        set_password(account, "másodík").unwrap();
        assert!(has_password(account).unwrap());
        assert_eq!(password(account).unwrap().as_deref(), Some("másodík"));
        delete_password(account).unwrap();
        assert!(!has_password(account).unwrap());
        assert_eq!(password(account).unwrap(), None);
    }
}
