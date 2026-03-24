use clap::{Parser, Subcommand};
use nixwars::*;

#[derive(Parser)]
#[command(name = "nixwars", about = "NixWars CLI — move, prove, publish")]
struct Cli {
    /// Ship name (flying, tournament, bbs, url, modern, pilot, play)
    #[arg(short, long, default_value = "flying")]
    ship: String,
    /// Use public pastebin (pastebin.xware.online) instead of local
    #[arg(long)]
    public: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show current ship state
    State,
    /// Show map around ship
    Map,
    /// Move ship (dx dy dz)
    Move {
        #[arg(allow_hyphen_values = true)]
        dx: i64,
        #[arg(allow_hyphen_values = true)]
        dy: i64,
        #[arg(allow_hyphen_values = true)]
        dz: i64,
    },
    /// Warp to sector
    Warp { sector: i64 },
    /// Build a ZKP proof of current state
    Prove,
    /// Build proof and publish to pastebin
    Publish,
    /// Import a move/proof from pastebin paste ID
    Import { id: String },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut ship = Ship::load(&cli.ship)?;
    let base = if cli.public { PASTE_PUBLIC } else { paste_base() };

    match cli.cmd {
        Cmd::State => {
            println!("{}", serde_json::to_string_pretty(&ship)?);
        }
        Cmd::Map => {
            render_map(&ship);
        }
        Cmd::Move { dx, dy, dz } => {
            ship.apply_move(Move { action: "move".into(), dx, dy, dz, sector: None });
            ship.save()?;
            println!("→ ({},{},{}) credits={}", ship.x, ship.y, ship.z, ship.credits);
        }
        Cmd::Warp { sector } => {
            ship.apply_move(Move { action: "warp".into(), dx: 0, dy: 0, dz: 0, sector: Some(sector) });
            ship.save()?;
            println!("⚡ Warped to sector {}", sector);
        }
        Cmd::Prove => {
            let proof = ship.build_proof();
            ship.save()?;
            println!("commitment: {}", proof.commitment);
            println!("fractran:   {}", proof.fractran);
            println!("hash:       {}", proof.hash);
        }
        Cmd::Publish => {
            let proof = ship.build_proof();
            ship.save()?;
            let resp = paste::publish(&proof, &cli.ship, base)?;
            println!("commitment: {}", proof.commitment);
            println!("paste:      {}", resp.id);
            println!("local:      {}/paste/{}", PASTE_LOCAL, resp.id);
            println!("public:     {}/paste/{}", PASTE_PUBLIC, resp.id);
        }
        Cmd::Import { id } => {
            let raw = paste::get_raw(&id, base)?;
            if let Ok(remote) = serde_json::from_str::<Ship>(&raw) {
                println!("Imported {} state: ({},{},{}) sector={}", remote.ship, remote.x, remote.y, remote.z, remote.sector);
                if let Some(p) = remote.proofs.last() {
                    let check = sha256(&format!("{}{}", p.prev, p.hash));
                    if check == p.commitment {
                        println!("✅ Proof verified: {}", &p.commitment[..16]);
                    } else {
                        println!("❌ Proof INVALID");
                    }
                }
            } else {
                println!("{}", raw);
            }
        }
    }
    Ok(())
}
