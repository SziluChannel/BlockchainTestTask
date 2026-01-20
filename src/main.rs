use std::str::FromStr;

use actix_governor::GovernorConfigBuilder;
use actix_web::{App, HttpResponse, HttpServer, Responder, get, web};
use subxt::{OnlineClient, SubstrateConfig, utils::AccountId32};

#[actix_web::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let governor = GovernorConfigBuilder::default()
        .requests_per_minute(1)
        .finish()
        .ok_or("Error building governor")?;
    let governor_conf = std::sync::Arc::new(governor);

    HttpServer::new(move || {
        App::new()
            .wrap(actix_governor::Governor::new(&governor_conf))
            .service(info)
    })
    .bind(("127.0.0.1", 8082))?
    .run()
    .await?;
    Ok(())
}

async fn connect() -> Result<OnlineClient<SubstrateConfig>, Box<dyn std::error::Error>> {
    let url = "wss://testnet-gw1.mosaicchain.io/testnet-blockchain-1/chain";
    let api = OnlineClient::<SubstrateConfig>::from_url(url).await?;
    Ok(api)
}

#[get("/accounts/{address}")]
async fn info(address: web::Path<String>) -> impl Responder {
    let api = match connect().await {
        Ok(api) => api,
        Err(_) => {
            return HttpResponse::InternalServerError().body("Failed to connect to the blockchain");
        }
    };

    let address = match AccountId32::from_str(address.as_str()) {
        Ok(address) => address,
        Err(_) => {
            return HttpResponse::InternalServerError().body("Failed to parse address");
        }
    };

    let query = subxt::dynamic::storage(
        "System",
        "Account",
        vec![subxt::dynamic::Value::from_bytes(address)],
    );

    let res = match api.storage().at_latest().await {
        Ok(res) => match res.fetch(&query).await {
            Ok(res) => res,
            Err(_) => {
                return HttpResponse::InternalServerError().body("Failed to fetch account info");
            }
        },
        Err(_) => {
            return HttpResponse::InternalServerError().body("Failed to fetch account info");
        }
    };

    if let Some(value) = res {
        let account_info = match value.to_value() {
            Ok(account_info) => account_info,
            Err(_) => {
                return HttpResponse::InternalServerError().body("Failed to parse account info");
            }
        };
        return HttpResponse::Ok().json(account_info);
    } else {
        HttpResponse::NotFound().body("Account not found")
    }
}
