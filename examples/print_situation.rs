//! Rough Rust equivalent of the reference C# test client's
//! `--printsituation` / `--sendsymbol` commands.
//!
//! Run against a local TacticalAPI endpoint:
//! ```sh
//! cargo run --example print_situation -- 53.0793 8.8017
//! ```

use tacticalapi_rs::client::grpc::GrpcSituationClient;
use tacticalapi_rs::client::SituationClient;
use tacticalapi_rs::domain::location::{GeoPoint, Location};
use tacticalapi_rs::domain::property::FieldUpdate;
use tacticalapi_rs::domain::{MilSymbolCode, SymbolUpdate};
use tacticalapi_rs::identity::StaticReporter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let client = GrpcSituationClient::connect("http://localhost:4268").await?;
    let reporter = StaticReporter::fallback();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [lat, lon] = args.as_slice() {
        let point = GeoPoint::new(lat.parse()?, lon.parse()?);
        let update = SymbolUpdate::builder()
            .symbol_identifier(FieldUpdate::set(MilSymbolCode::mil2525c(
                "SFGPEWTM--*****",
            )))
            .location(FieldUpdate::set(Location::Point {
                name: None,
                point,
                course_deg: None,
                speed_mps: None,
            }))
            .build()
            .to_update(uuid::Uuid::new_v4(), &reporter);

        client
            .add_or_update_situation_objects(vec![update])
            .await?;
        println!("sent symbol at {lat}, {lon}");
        return Ok(());
    }

    for object in client.get_situation_objects().await? {
        println!("{object:#?}");
    }

    Ok(())
}
