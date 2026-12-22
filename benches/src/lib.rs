//! The messages of the measurements: those of an S11 attach of a lab, go-gtp's Create
//! Session Request, and the workloads.

use oxirush_gtpv2c::table::{Form, ie_type_info};
use oxirush_gtpv2c::*;

/// The fixtures of the crate, which the measurements read.
const CAPTURES: &str = include_str!("../../tests/captures/messages.tsv");
const VECTORS: &str = include_str!("../../tests/vectors/go-gtp.tsv");

/// The messages of the measurements, by name.
pub fn messages() -> Vec<(&'static str, Vec<u8>)> {
    let captured: Vec<(&str, &str, &str, Vec<u8>)> = CAPTURES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            (
                fields[1],
                fields[2],
                fields[4],
                hex::decode(fields[5]).unwrap(),
            )
        })
        .collect();
    // The first message of a type on S11, from the MME (127.0.0.2) or to it
    let first = |message_type: u8, from_mme: bool| {
        captured
            .iter()
            .find(|(_, source, interface, octets)| {
                *interface == "S11"
                    && octets[1] == message_type
                    && (*source == "127.0.0.2") == from_mme
            })
            .map(|(_, _, _, octets)| octets.clone())
            .unwrap()
    };
    let vector = VECTORS
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .find(|fields| fields[0] == "create-session-req_test.go")
        .map(|fields| hex::decode(fields[2]).unwrap())
        .unwrap();
    let mut messages = vec![
        ("echo", hex::decode("40010009000001000300010005").unwrap()),
        ("csr", first(32, true)),
        ("csresp", first(33, false)),
        ("mbr", first(34, true)),
        ("go-gtp-csr", vector),
    ];
    for (number, _, _, octets) in captured {
        messages.push((format!("capture:{number}").leak(), octets));
    }
    messages
}

fn octets(octets: &[u8]) -> u64 {
    octets.len() as u64 + u64::from(octets.first().copied().unwrap_or(0))
}

fn f_teid(f: &FTeid) -> u64 {
    u64::from(f.teid)
        + u64::from(f.interface_type.value())
        + f.ipv4.map_or(0, |a| u64::from(a.to_bits()))
}

fn raw(raw: &[RawIe]) -> u64 {
    raw.iter()
        .map(|ie| u64::from(ie.ie_type) + octets(&ie.octets))
        .sum()
}

/// The values of a decoded message that an MME or an SGW takes from it, read: those of a
/// Create Session Request, of its response and of a Modify Bearer Request.
pub fn read(message: &Message) -> u64 {
    let mut sum = u64::from(message.header.sequence);
    match &message.body {
        Body::CreateSessionRequest(request) => {
            sum += request.imsi.as_ref().map_or(0, |imsi| octets(&imsi.0));
            sum += request
                .msisdn
                .as_ref()
                .map_or(0, |msisdn| octets(&msisdn.0));
            sum += request.me_identity.as_ref().map_or(0, |mei| octets(&mei.0));
            sum += request
                .rat_type
                .as_ref()
                .map_or(0, |rat| u64::from(rat.value.value()));
            sum += request
                .sender_f_teid_for_control_plane
                .as_ref()
                .map_or(0, f_teid);
            sum += request
                .pgw_s5_s8_address_for_control_plane_or_pmip
                .as_ref()
                .map_or(0, f_teid);
            sum += request
                .access_point_name
                .as_ref()
                .map_or(0, |apn| octets(&apn.0));
            sum += request
                .selection_mode
                .as_ref()
                .map_or(0, |mode| u64::from(mode.value.value()));
            sum += request
                .pdn_type
                .as_ref()
                .map_or(0, |pdn| u64::from(pdn.value.value()));
            sum += request
                .pdn_address_allocation
                .as_ref()
                .map_or(0, |paa| paa.ipv4.map_or(0, |a| u64::from(a.to_bits())));
            sum += request
                .aggregate_maximum_bit_rate
                .as_ref()
                .map_or(0, |ambr| u64::from(ambr.uplink) + u64::from(ambr.downlink));
            sum += request
                .protocol_configuration_options
                .as_ref()
                .map_or(0, |pco| octets(&pco.0));
            for bearer in &request.bearer_contexts_to_be_created {
                sum += bearer
                    .eps_bearer_id
                    .as_ref()
                    .map_or(0, |ebi| u64::from(ebi.value));
                sum += bearer.bearer_level_qos.as_ref().map_or(0, |qos| {
                    u64::from(qos.qci) + u64::from(qos.pl) + qos.mbr_uplink.0
                });
                sum += bearer.s1_u_enodeb_f_teid.as_ref().map_or(0, f_teid);
                sum += bearer.s5_s8_u_sgw_f_teid.as_ref().map_or(0, f_teid);
                sum += raw(&bearer.raw);
            }
            sum += request
                .recovery
                .as_ref()
                .map_or(0, |recovery| u64::from(recovery.value));
            sum += raw(&request.raw);
        }
        Body::CreateSessionResponse(response) => {
            sum += response
                .cause
                .as_ref()
                .map_or(0, |cause| u64::from(cause.value.value()));
            sum += response
                .sender_f_teid_for_control_plane
                .as_ref()
                .map_or(0, f_teid);
            sum += response
                .pdn_address_allocation
                .as_ref()
                .map_or(0, |paa| paa.ipv4.map_or(0, |a| u64::from(a.to_bits())));
            sum += response
                .aggregate_maximum_bit_rate
                .as_ref()
                .map_or(0, |ambr| u64::from(ambr.uplink) + u64::from(ambr.downlink));
            sum += response
                .protocol_configuration_options
                .as_ref()
                .map_or(0, |pco| octets(&pco.0));
            for bearer in &response.bearer_contexts_created {
                sum += bearer
                    .eps_bearer_id
                    .as_ref()
                    .map_or(0, |ebi| u64::from(ebi.value));
                sum += bearer
                    .cause
                    .as_ref()
                    .map_or(0, |cause| u64::from(cause.value.value()));
                sum += bearer.s1_u_sgw_f_teid.as_ref().map_or(0, f_teid);
                sum += raw(&bearer.raw);
            }
            sum += raw(&response.raw);
        }
        Body::ModifyBearerRequest(request) => {
            for bearer in &request.bearer_contexts_to_be_modified {
                sum += bearer
                    .eps_bearer_id
                    .as_ref()
                    .map_or(0, |ebi| u64::from(ebi.value));
                sum += bearer.s1_enodeb_f_teid.as_ref().map_or(0, f_teid);
                sum += raw(&bearer.raw);
            }
            sum += raw(&request.raw);
        }
        _ => {}
    }
    sum
}

/// The IEs of a message, depth first, framed and not decoded: the length of each.
pub fn frame(octets: &[u8]) -> u64 {
    fn walk(ies: framing::Ies) -> u64 {
        let mut sum = 0;
        for ie in ies.flatten() {
            sum += u64::from(ie.length);
            if ie_type_info(ie.ie_type).is_some_and(|info| info.form == Form::Grouped) {
                sum += walk(ie.ies());
            }
        }
        sum
    }
    let (_, _, ies) = framing::message_ies(octets).unwrap();
    walk(ies)
}
