//! The messages of the measurements: those of an S11 attach of a lab, go-gtp's Create
//! Session Request, and the workloads.

use oxirush_gtpv2c::table::{Form, ie_type_info};
use oxirush_gtpv2c::*;

/// The fixtures of the crate, which the measurements read.
const CAPTURES: &str = include_str!("../../tests/captures/messages.tsv");
const VECTORS: &str = include_str!("../../tests/vectors/go-gtp.tsv");

/// Synthetic EPS contexts for checking and writing, with and without vectors.
fn relocation(full: bool) -> Vec<u8> {
    let source = FTeid::ipv4(InterfaceType::S10N26MmeGtpC, 1, [10, 0, 0, 1].into());
    let mut context = MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default();
    if full {
        context.quadruplets = vec![Quadruplet::default(); 5];
        context.nh = Some(NextHop::default());
        context.drx_parameter = Some([0; 2]);
        context.subscribed_ue_ambr = Some(UeAmbr::default());
        context.used_ue_ambr = Some(UeAmbr::default());
        context.old_security_context = Some(OldSecurityContext::default());
        context.later.octet_a = Some(0);
    }
    let request = ForwardRelocationRequest::new(source)
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(FTeid::ipv4(
            InterfaceType::S11S4SgwGtpC,
            2,
            [10, 0, 0, 2].into(),
        ))
        .with_sgw_node_name(Fqdn::new("sgw.example").unwrap())
        .with_s1_ap_cause(FCause::new([0, 0]))
        .with_mme_sgsn_amf_ue_mm_context_eps(context);
    Message::tunnel(0, 1, request).encode().unwrap()
}

fn malformed_group() -> Vec<u8> {
    let mut request = ModifyBearerRequest::default();
    // A Bearer Context whose EBI IE lacks the octet its length announces.
    request.raw.push(RawIe::new(93, 0, [73, 0, 1, 0]));
    Message::tunnel(1, 1, request).encode().unwrap()
}

fn piggybacked() -> Vec<u8> {
    let accepted = CauseValue::RequestAccepted;
    let bearer = BearerContextInCreateBearerResponse::new(6, accepted);
    let response = CreateBearerResponse::new(accepted, [bearer]);
    let existing = BearerContextToBeModifiedInModifyBearerRequest::new(5);
    let request = ModifyBearerRequest::default().with_bearer_contexts_to_be_modified(existing);
    let mut datagram = Vec::new();
    let pair = [
        Message::tunnel(1, 21, response),
        Message::tunnel(1, 32, request),
    ];
    Message::encode_datagram(&pair, &mut datagram).unwrap();
    datagram
}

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
        ("eps", relocation(false)),
        ("eps-full", relocation(true)),
        ("bad-group", malformed_group()),
        ("pair", piggybacked()),
    ];
    for (number, _, _, octets) in captured {
        messages.push((format!("capture:{number}").leak(), octets));
    }
    messages
}

/// The same field reads feed both the timed sum and the comparison with go-gtp.
pub fn read_values(message: &Message, mut field: impl FnMut(&'static str, u64)) {
    fn octets(name: &'static str, value: &[u8], field: &mut impl FnMut(&'static str, u64)) {
        field(name, value.len() as u64);
        field(name, u64::from(value.first().copied().unwrap_or(0)));
    }
    fn f_teid(f: &FTeid, field: &mut impl FnMut(&'static str, u64)) {
        field("teid", f.teid.into());
        field("interface", f.interface_type.value().into());
        if let Some(address) = f.ipv4 {
            field("ipv4", address.to_bits().into());
        }
    }
    fn session(
        paa: Option<&Paa>,
        ambr: Option<&Ambr>,
        pco: Option<&Pco>,
        field: &mut impl FnMut(&'static str, u64),
    ) {
        if let Some(address) = paa.and_then(|paa| paa.ipv4) {
            field("paa", address.to_bits().into());
        }
        if let Some(ambr) = ambr {
            field("ambr-up", ambr.uplink.into());
            field("ambr-down", ambr.downlink.into());
        }
        if let Some(pco) = pco {
            octets("pco", &pco.0, field);
        }
    }

    field("sequence", message.header.sequence.into());
    match &message.body {
        Body::CreateSessionRequest(request) => {
            if let Some(imsi) = &request.imsi {
                octets("imsi", &imsi.0, &mut field);
            }
            if let Some(msisdn) = &request.msisdn {
                octets("msisdn", &msisdn.0, &mut field);
            }
            if let Some(mei) = &request.me_identity {
                octets("mei", &mei.0, &mut field);
            }
            if let Some(rat) = &request.rat_type {
                field("rat", rat.value.value().into());
            }
            if let Some(sender) = &request.sender_f_teid_for_control_plane {
                f_teid(sender, &mut field);
            }
            if let Some(pgw) = &request.pgw_control_plane_f_teid {
                f_teid(pgw, &mut field);
            }
            if let Some(apn) = &request.access_point_name {
                octets("apn", &apn.0, &mut field);
            }
            if let Some(mode) = &request.selection_mode {
                field("selection", mode.value.value().into());
            }
            if let Some(pdn) = &request.pdn_type {
                field("pdn", pdn.value.value().into());
            }
            session(
                request.pdn_address_allocation.as_ref(),
                request.aggregate_maximum_bit_rate.as_ref(),
                request.protocol_configuration_options.as_ref(),
                &mut field,
            );
            for bearer in &request.bearer_contexts_to_be_created {
                if let Some(ebi) = &bearer.eps_bearer_id {
                    field("ebi", ebi.value.into());
                }
                if let Some(qos) = &bearer.bearer_level_qos {
                    field("qci", qos.qci.into());
                    field("priority", qos.pl.into());
                    field("mbr-up", qos.mbr_uplink.0);
                }
                if let Some(enb) = &bearer.s1_u_enodeb_f_teid {
                    f_teid(enb, &mut field);
                }
                if let Some(sgw) = &bearer.s5_s8_u_sgw_f_teid {
                    f_teid(sgw, &mut field);
                }
            }
            if let Some(recovery) = &request.recovery {
                field("recovery", recovery.value.into());
            }
        }
        Body::CreateSessionResponse(response) => {
            if let Some(cause) = &response.cause {
                field("cause", cause.value.value().into());
            }
            if let Some(sender) = &response.sender_f_teid_for_control_plane {
                f_teid(sender, &mut field);
            }
            session(
                response.pdn_address_allocation.as_ref(),
                response.aggregate_maximum_bit_rate.as_ref(),
                response.protocol_configuration_options.as_ref(),
                &mut field,
            );
            for bearer in &response.bearer_contexts_created {
                if let Some(ebi) = &bearer.eps_bearer_id {
                    field("ebi", ebi.value.into());
                }
                if let Some(cause) = &bearer.cause {
                    field("cause", cause.value.value().into());
                }
                if let Some(sgw) = &bearer.s1_u_sgw_f_teid {
                    f_teid(sgw, &mut field);
                }
            }
        }
        Body::ModifyBearerRequest(request) => {
            for bearer in &request.bearer_contexts_to_be_modified {
                if let Some(ebi) = &bearer.eps_bearer_id {
                    field("ebi", ebi.value.into());
                }
                if let Some(enb) = &bearer.s1_enodeb_f_teid {
                    f_teid(enb, &mut field);
                }
            }
        }
        _ => {}
    }
}

/// Decodes into a sum so the timed operation need not allocate a list.
pub fn read(message: &Message) -> u64 {
    let mut sum = 0;
    read_values(message, |_, value| sum += value);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_synthetic_fixtures_exercise_their_named_paths() {
        for full in [false, true] {
            let wire = relocation(full);
            let request = Message::decode(&wire).unwrap();
            assert!(request.check().is_empty());
            let eps = request
                .body::<ForwardRelocationRequest>()
                .unwrap()
                .mme_sgsn_amf_ue_mm_context_eps()
                .unwrap();
            assert_eq!(eps.old_security_context.is_some(), full);
            assert_eq!(eps.quadruplets.len(), if full { 5 } else { 0 });
        }
        let wire = malformed_group();
        let request = Message::decode(&wire).unwrap();
        assert!(
            request
                .check()
                .iter()
                .any(|d| d.cause == Some(CauseValue::InvalidLength))
        );

        let wire = piggybacked();
        assert_eq!(framing::check_piggyback(&wire), None);
        let pair = Message::decode_datagram(&wire);
        assert_eq!(pair.len(), 2);
        for part in pair {
            assert!(part.unwrap().check().is_empty());
        }
    }
}
