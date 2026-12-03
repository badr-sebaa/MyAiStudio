//! Coffre-fort des secrets (clés API, jetons OAuth).
//!
//! Chaque secret est chiffré en AES-256-GCM dans la base SQLite. La clé maître est
//! rangée dans le Gestionnaire d'identification Windows ; sous macOS et Linux (ou si
//! le gestionnaire est indisponible) elle est conservée dans un fichier local protégé.
//! Sous macOS, le trousseau n'est pas utilisé : avec une application non signée par
//! Apple, il redemanderait le mot de passe de la session après chaque mise à jour.
//!
//! Une valeur témoin chiffrée dans la base permet de reconnaître la bonne clé maître
//! si plusieurs sont disponibles, et de repartir proprement si elle a été perdue.

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::util::now;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use rusqlite::{params, OptionalExtension};
use std::path::Path;

pub struct Vault {
    key: [u8; 32],
    pub storage: &'static str,
}

const KEYCHAIN: &str = "Gestionnaire d'identification Windows";
const FILE: &str = "fichier local protégé";
const CHECK_NAME: &str = "__vault_check__";
const CHECK_VALUE: &str = "MyIAStudio";

#[cfg(target_os = "windows")]
mod keychain {
    const SERVICE: &str = "MyIAStudio";
    const USER: &str = "vault-master-key";

    pub fn get() -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(SERVICE, USER).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn set(value: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, USER).map_err(|e| e.to_string())?;
        entry.set_password(value).map_err(|e| e.to_string())
    }
}

#[cfg(not(target_os = "windows"))]
mod keychain {
    pub fn get() -> Result<Option<String>, String> {
        Ok(None)
    }
    pub fn set(_value: &str) -> Result<(), String> {
        Err("trousseau non utilisé sur cette plateforme".into())
    }
}

fn decode_key(hex_key: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(hex_key.trim()).ok()?;
    bytes.try_into().ok()
}

fn write_key_file(path: &Path, hex_key: &str) -> AppResult<()> {
    std::fs::write(path, hex_key)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn rows(db: &Db) -> AppResult<Vec<(String, Vec<u8>, Vec<u8>)>> {
    Ok(db.with(|c| {
        let mut st = c.prepare("SELECT name, nonce, data FROM secrets")?;
        let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        it.collect::<Result<Vec<_>, _>>()
    })?)
}

impl Vault {
    /// Charge (ou crée) la clé maître qui chiffre les secrets de cette base.
    pub fn load(app_data: &Path, db: &Db) -> AppResult<Self> {
        let key_file = app_data.join(".vault-key");
        let mut candidates: Vec<Vault> = Vec::new();
        let mut keychain_usable = true;
        let mut keychain_has_entry = false;
        match keychain::get() {
            Ok(Some(hex_key)) => {
                keychain_has_entry = true;
                if let Some(key) = decode_key(&hex_key) {
                    candidates.push(Vault { key, storage: KEYCHAIN });
                }
            }
            Ok(None) => {}
            Err(e) => {
                keychain_usable = false;
                log::warn!("Gestionnaire d'identification indisponible ({e}) : clé maître dans un fichier local");
            }
        }
        if let Ok(hex_key) = std::fs::read_to_string(&key_file) {
            if let Some(key) = decode_key(&hex_key) {
                candidates.push(Vault { key, storage: FILE });
            }
        }

        let all = rows(db)?;
        let check = all.iter().find(|r| r.0 == CHECK_NAME);
        let probe = check.or_else(|| all.first());
        let found = match probe {
            // La bonne clé est celle qui déchiffre la valeur témoin (ou un secret existant).
            Some((_, nonce, data)) => candidates.into_iter().find(|v| v.decrypt(nonce, data).is_ok()),
            // Base vide : n'importe quelle clé existante convient.
            None => candidates.into_iter().next(),
        };
        if let Some(v) = found {
            if check.is_none() {
                v.set(db, CHECK_NAME, CHECK_VALUE)?;
            }
            return Ok(v);
        }

        if !all.is_empty() {
            // Clé maître perdue : les secrets restants sont illisibles, on repart de zéro
            // (l'interface indiquera simplement les clés à ressaisir).
            log::error!("Clé maître introuvable : {} secret(s) illisible(s) supprimé(s).", all.len());
            db.with(|c| c.execute("DELETE FROM secrets", []))?;
        }
        let key: [u8; 32] = rand::random();
        let hex_key = hex::encode(key);
        // On n'écrase jamais une entrée existante du gestionnaire d'identification.
        let storage = if keychain_usable && !keychain_has_entry && keychain::set(&hex_key).is_ok() {
            KEYCHAIN
        } else {
            write_key_file(&key_file, &hex_key)?;
            FILE
        };
        let v = Vault { key, storage };
        v.set(db, CHECK_NAME, CHECK_VALUE)?;
        Ok(v)
    }

    #[cfg(test)]
    pub fn test() -> Self {
        Vault { key: [7u8; 32], storage: "test" }
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.key))
    }

    pub fn encrypt(&self, plaintext: &str) -> AppResult<(Vec<u8>, Vec<u8>)> {
        let nonce_bytes: [u8; 12] = rand::random();
        let data = self
            .cipher()
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_bytes())
            .map_err(|_| AppError::Msg("Échec du chiffrement".into()))?;
        Ok((nonce_bytes.to_vec(), data))
    }

    pub fn decrypt(&self, nonce: &[u8], data: &[u8]) -> AppResult<String> {
        if nonce.len() != 12 {
            return Err(AppError::Msg("Secret corrompu".into()));
        }
        let plain = self
            .cipher()
            .decrypt(Nonce::from_slice(nonce), data)
            .map_err(|_| AppError::Msg("Impossible de déchiffrer le secret (clé maître différente ?)".into()))?;
        String::from_utf8(plain).map_err(|_| AppError::Msg("Secret corrompu".into()))
    }

    pub fn set(&self, db: &Db, name: &str, value: &str) -> AppResult<()> {
        let (nonce, data) = self.encrypt(value)?;
        db.with(|c| {
            c.execute(
                "INSERT INTO secrets (name, nonce, data, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(name) DO UPDATE SET nonce = excluded.nonce, data = excluded.data, updated_at = excluded.updated_at",
                params![name, nonce, data, now()],
            )
        })?;
        Ok(())
    }

    pub fn get(&self, db: &Db, name: &str) -> AppResult<Option<String>> {
        let row: Option<(Vec<u8>, Vec<u8>)> = db.with(|c| {
            c.query_row("SELECT nonce, data FROM secrets WHERE name = ?1", params![name], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
        })?;
        match row {
            Some((nonce, data)) => Ok(Some(self.decrypt(&nonce, &data)?)),
            None => Ok(None),
        }
    }

    pub fn delete(&self, db: &Db, name: &str) -> AppResult<()> {
        db.with(|c| c.execute("DELETE FROM secrets WHERE name = ?1", params![name]))?;
        Ok(())
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let db = Db::memory().unwrap();
        let v = Vault::test();
        v.set(&db, "openai", "sk-test-123").unwrap();
        assert_eq!(v.get(&db, "openai").unwrap().as_deref(), Some("sk-test-123"));
        v.set(&db, "openai", "sk-other").unwrap();
        assert_eq!(v.get(&db, "openai").unwrap().as_deref(), Some("sk-other"));
        v.delete(&db, "openai").unwrap();
        assert!(v.get(&db, "openai").unwrap().is_none());
    }

    #[test]
    fn load_finds_the_right_key() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::memory().unwrap();
        let v1 = Vault::load(dir.path(), &db).unwrap();
        v1.set(&db, "openai", "sk-1").unwrap();
        // Rechargement : même clé, secret lisible.
        let v2 = Vault::load(dir.path(), &db).unwrap();
        assert_eq!(v2.get(&db, "openai").unwrap().as_deref(), Some("sk-1"));
        // Clé perdue : on repart proprement, sans secrets illisibles.
        write_key_file(&dir.path().join(".vault-key"), &hex::encode([9u8; 32])).unwrap();
        let v3 = Vault::load(dir.path(), &db).unwrap();
        assert!(v3.get(&db, "openai").unwrap().is_none());
        v3.set(&db, "openai", "sk-2").unwrap();
        let v4 = Vault::load(dir.path(), &db).unwrap();
        assert_eq!(v4.get(&db, "openai").unwrap().as_deref(), Some("sk-2"));
    }
}
