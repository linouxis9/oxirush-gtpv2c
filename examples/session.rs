//! An MME and an SGW in one process: a session, the tunnel of the base station (eNB), and the
//! release. The SGW accepts each request, and forwards no packet.
//!
//! ```sh
//! cargo run --example session --features endpoint
//! ```

use std::net::{Ipv4Addr, SocketAddr};

use oxirush_gtpv2c::endpoint::Endpoint;
use oxirush_gtpv2c::node::NodeConfig;
use oxirush_gtpv2c::*;

type Error = Box<dyn std::error::Error + Send + Sync>;

const IP: Ipv4Addr = Ipv4Addr::LOCALHOST;
const OK: CauseValue = CauseValue::RequestAccepted;
// Each side chooses the TEID that the other one writes in its messages
const MME_TEID: u32 = 0x11;
const SGW_TEID: u32 = 0x22;

/// Answers the requests of the MME.
async fn sgw(mut endpoint: Endpoint) {
    while let Some(incoming) = endpoint.incoming().await {
        println!("SGW received {}", incoming.message);
        let answer: OwnedBody = match &incoming.message.body {
            Body::CreateSessionRequest(_) => {
                let s1u = FTeid::ipv4(InterfaceType::S1uSgwGtpU, 0x2001, IP);
                let bearer = BearerContextCreatedInCreateSessionResponse::new(5, OK)
                    .with_s1_u_sgw_f_teid(s1u);
                let s11 = FTeid::ipv4(InterfaceType::S11S4SgwGtpC, SGW_TEID, IP);
                CreateSessionResponse::new(OK, [bearer])
                    .with_sender_f_teid_for_control_plane(s11)
                    .with_pdn_address_allocation(Paa::ipv4(Ipv4Addr::new(10, 60, 0, 1)))
                    .into()
            }
            Body::ModifyBearerRequest(_) => ModifyBearerResponse::new(OK).into(),
            Body::DeleteSessionRequest(_) => DeleteSessionResponse::new(OK).into(),
            _ => continue, // No answer: the MME sends the request again
        };
        // One failed answer does not end the loop
        let answer = Message::tunnel(MME_TEID, 0, answer);
        if let Err(error) = incoming.respond(answer).await {
            eprintln!("SGW sent no answer: {error}");
        }
    }
}

fn accepted(response: &Message) -> Result<(), Error> {
    println!("MME received {response}");
    if response.cause() == Some(OK) {
        return Ok(());
    }
    Err(format!("the SGW did not accept the request: {response:?}").into())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    // Real nodes use port 2123, and count their starts
    let any = SocketAddr::from((IP, 0));
    let gateway = Endpoint::bind(any, NodeConfig::new(1)).await?;
    let to = gateway.handle().local_addr();
    tokio::spawn(sgw(gateway));
    let endpoint = Endpoint::bind(any, NodeConfig::new(1)).await?;
    let mme = endpoint.handle();

    // 1. The session, with the default bearer 5
    let s11 = FTeid::ipv4(InterfaceType::S11MmeGtpC, MME_TEID, IP);
    let qos = BearerLevelQualityOfService::new(9).with_priority_level(8);
    let bearer = BearerContextToBeCreatedInCreateSessionRequest::new(5, qos);
    let apn = Apn::new("internet.mnc093.mcc208.gprs")?;
    let create = CreateSessionRequest::new(RatTypeValue::Eutran, s11, apn, [bearer])
        .with_imsi(Imsi::new("208930000000001")?)
        .with_pdn_type(PdnTypeValue::Ipv4)
        .with_pdn_address_allocation(Paa::ipv4(Ipv4Addr::UNSPECIFIED));
    let response = mme.request(to, Message::tunnel(0, 0, create)).await?;
    accepted(&response)?;
    let created = response.body::<CreateSessionResponse>()?;
    let teid = created.sender_f_teid_for_control_plane()?.teid;
    let s1u = created.bearer_contexts_created()?[0].s1_u_sgw_f_teid()?;
    println!(
        "The eNB sends the data of the phone to TEID {:#x}",
        s1u.teid
    );

    // 2. The eNB has its tunnel: the SGW sends the data for the phone there
    let enb = FTeid::ipv4(InterfaceType::S1uEnodebGtpU, 0x3001, IP);
    let bearer = BearerContextToBeModifiedInModifyBearerRequest::new(5).with_s1_enodeb_f_teid(enb);
    let modify = ModifyBearerRequest::default().with_bearer_contexts_to_be_modified(bearer);
    accepted(&mme.request(to, Message::tunnel(teid, 0, modify)).await?)?;

    // 3. The phone leaves
    let delete = DeleteSessionRequest::default().with_linked_eps_bearer_id(5);
    accepted(&mme.request(to, Message::tunnel(teid, 0, delete)).await?)
}
