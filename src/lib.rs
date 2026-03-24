use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const STATE_DIR: &str = "/var/lib/nixwars";
pub const PASTE_LOCAL: &str = "https://solana.solfunmeme.com/pastebin";
pub const PASTE_PUBLIC: &str = "https://pastebin.xware.online";

pub fn paste_base() -> &'static str {
    // Use local when on the same host, public otherwise
    if std::env::var("NIXWARS_PASTE").ok().as_deref() == Some("public") {
        PASTE_PUBLIC
    } else {
        PASTE_LOCAL
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ship {
    pub ship: String,
    pub port: u16,
    pub sector: i64,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub credits: i64,
    pub moves: Vec<Move>,
    #[serde(default)]
    pub proofs: Vec<Proof>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Move {
    pub action: String,
    pub dx: i64,
    pub dy: i64,
    pub dz: i64,
    #[serde(default)]
    pub sector: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proof {
    pub hash: String,
    pub prev: String,
    pub commitment: String,
    pub fractran: u64,
    pub state_json: String,
}

#[derive(Debug, Deserialize)]
pub struct PasteResponse {
    pub id: String,
    #[serde(default)]
    pub cid: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

impl Ship {
    pub fn load(name: &str) -> anyhow::Result<Self> {
        let p = format!("{}/ship-{}.json", STATE_DIR, name);
        match std::fs::read_to_string(&p) {
            Ok(s) => Ok(serde_json::from_str(&s)?),
            Err(_) => Ok(Self::new(name)),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let p = format!("{}/ship-{}.json", STATE_DIR, self.ship);
        std::fs::write(&p, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    fn new(name: &str) -> Self {
        let port = match name {
            "tournament" => 8111, "bbs" => 8112, "url" => 8113,
            "flying" => 8114, "modern" => 8115, "pilot" => 8116,
            "play" => 8117, _ => 8114,
        };
        Self { ship: name.into(), port, sector: 0, x: 0, y: 0, z: 0,
               credits: 1_000_000, moves: vec![], proofs: vec![] }
    }

    pub fn apply_move(&mut self, m: Move) {
        self.x += m.dx;
        self.y += m.dy;
        self.z += m.dz;
        if let Some(s) = m.sector { self.sector = s; }
        self.moves.push(m);
    }

    pub fn build_proof(&mut self) -> Proof {
        let state_json = serde_json::to_string(self).unwrap();
        let hash = sha256(&state_json);
        let prev = self.proofs.last()
            .map(|p| p.commitment.clone())
            .unwrap_or_else(|| "0".repeat(64));
        let commitment = sha256(&format!("{}{}", prev, hash));
        // FRACTRAN encoding: 2^|x| * 3^|y| * 5^|z| * 7^sector
        let fractran = 2u64.pow(self.x.unsigned_abs() as u32)
            * 3u64.saturating_pow(self.y.unsigned_abs() as u32)
            * 5u64.saturating_pow(self.z.unsigned_abs() as u32)
            * 7u64.saturating_pow(self.sector.unsigned_abs() as u32);
        let proof = Proof { hash, prev, commitment, fractran, state_json };
        self.proofs.push(proof.clone());
        proof
    }
}

pub fn sha256(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    format!("{:x}", h.finalize())
}

pub mod paste {
    use super::*;

    pub fn publish(proof: &Proof, ship: &str, base: &str) -> anyhow::Result<PasteResponse> {
        let keywords: Vec<&str> = vec!["nixwars", ship, "zkp", "proof"];
        let body = serde_json::json!({
            "content": proof.state_json,
            "title": format!("nixwars {} proof {}", ship, &proof.commitment[..8]),
            "keywords": keywords,
        });
        let resp: PasteResponse = ureq::post(&format!("{}/paste", base))
            .set("Content-Type", "application/json")
            .send_json(body)?
            .into_json()?;
        Ok(resp)
    }

    pub fn get_raw(id: &str, base: &str) -> anyhow::Result<String> {
        Ok(ureq::get(&format!("{}/raw/{}", base, id)).call()?.into_string()?)
    }

    pub fn get_thread(id: &str, base: &str) -> anyhow::Result<String> {
        Ok(ureq::get(&format!("{}/thread/{}", base, id)).call()?.into_string()?)
    }
}

// Simple 2D map display
pub fn render_map(ship: &Ship) {
    let r = 5i64;
    println!("  Sector {} — ({},{},{})", ship.sector, ship.x, ship.y, ship.z);
    for dy in (-r..=r).rev() {
        let mut row = String::new();
        for dx in -r..=r {
            if dx == 0 && dy == 0 { row.push('⛵'); }
            else if ship.moves.iter().any(|m| {
                let mut cx = 0i64; let mut cy = 0i64;
                cx += m.dx; cy += m.dy;
                cx == ship.x + dx && cy == ship.y + dy
            }) { row.push('·'); }
            else { row.push(' '); }
            row.push(' ');
        }
        println!("{:>3} │{}", ship.y + dy, row);
    }
}
