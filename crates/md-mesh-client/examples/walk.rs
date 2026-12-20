//! Reads one note of a mesh over HTTP, and says where each of its links goes.
//!
//! ```text
//! cargo run -p md-mesh-client --example walk -- <share link> [note]
//! cargo run -p md-mesh-client --example walk -- <node address> [note]
//! MD_MESH_TOKEN=<token> cargo run -p md-mesh-client --example walk -- <node address> [note]
//! ```
//!
//! With a node's address and no token, it reads the node's first public
//! mesh. The note is mesh-relative, `Home.md` if not given. Only paths are
//! printed, never an address, since a share link's holds its token.

use md_mesh_client::{Client, Target};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let address = args.next().ok_or("give a share link, or a node's address, with MD_MESH_TOKEN set for a mesh that isn't public")?;
    let note = args.next().unwrap_or_else(|| "Home.md".into());
    let token = std::env::var("MD_MESH_TOKEN").ok();

    let client = Client::new(&address, token.as_deref())?;
    let found = client.discover()?;
    let names: Vec<&str> = found.meshes.iter().map(|served| served.name.as_str()).collect();
    println!("{} speaks {}, serving {}", found.node, found.md_mesh, names.join(", "));
    let name = names.first().ok_or("the node serves no mesh to this token")?;
    let mesh = client.open(name)?;
    println!("{name}: {} files in the index", mesh.files().len());

    let text = client.read_text(&mesh, &note)?;
    let (_, body) = md_mesh_core::frontmatter::split(&text);
    println!("{name}/{note}: {} bytes", text.len());
    for link in md_mesh_core::links::find(body) {
        let goes = match mesh.resolve(&link, &note) {
            Target::Note(found) | Target::File(found) => found.path,
            Target::Ambiguous(founds) => {
                let paths: Vec<String> = founds.into_iter().map(|found| found.path).collect();
                format!("ambiguous: {}", paths.join(", "))
            }
            Target::Unresolved => "nothing".into(),
            Target::Dead => "dead".into(),
            Target::External(_) => "a URL".into(),
        };
        println!("  {} -> {goes}", link.label);
    }
    Ok(())
}
