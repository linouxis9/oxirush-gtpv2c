/*
   OxiRush
   Copyright 2026 Valentin D'Emmanuele

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

   http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
*/

//! The six types of MM Context share one row in Tables 7.3.1-1, 7.3.6-1 and 7.3.9-1.

use oxirush_gtpv2c::identity::Rates;
use oxirush_gtpv2c::*;

fn sender() -> FTeid {
    FTeid::ipv4(InterfaceType::S10N26MmeGtpC, 1, [10, 0, 0, 1].into())
}

fn pdn_connection(interface: InterfaceType) -> PdnConnectionInForwardRelocationRequest<'static> {
    PdnConnectionInForwardRelocationRequest::new(
        Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
        5,
        FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 3, [192, 0, 2, 3].into()),
        Ambr::new(Rates {
            uplink: 1000,
            downlink: 2000,
        })
        .unwrap(),
    )
    .with_bearer_contexts(
        BearerContextInForwardRelocationRequest::new(
            5,
            FTeid::ipv4(interface, 4, [192, 0, 2, 2].into()),
            BearerLevelQualityOfService::new(9).with_priority_level(8),
        )
        .with_pgw_s5_s8_ip_address_and_teid_for_user_plane(FTeid::ipv4(
            InterfaceType::S5S8PgwGtpU,
            5,
            [192, 0, 2, 3].into(),
        )),
    )
}

fn relocation<'a>() -> ForwardRelocationRequest<'a> {
    let sgw = FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 2, [10, 0, 0, 2].into());
    ForwardRelocationRequest::new(sender())
        .with_mme_sgsn_amf_ue_eps_pdn_connections(pdn_connection(InterfaceType::S1uSgwGtpU))
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw)
        .with_sgw_node_name(Fqdn::new("sgw.example").unwrap())
        .with_s1_ap_cause(FCause::new([0, 0]))
}

fn check(message: Message<'_>) -> Vec<Deviation> {
    let octets = message.encode().unwrap();
    let decoded = Message::decode(&octets).unwrap();
    assert!(decoded.encode().unwrap() == octets);
    let found = decoded.check();
    assert_eq!(found, message.check());
    found
}

#[test]
fn an_undecodable_mm_context_is_present() {
    let request = |instance, value: &[u8]| {
        let mut request = relocation();
        request.raw.push(RawIe::new(107, instance, value));
        check(Message::tunnel(0, 1, request))
    };
    let answer = |cause| Cause::new(cause).with_offending_ie(OffendingIe::new(107, 0));
    let missing = request(1, &[0]);
    assert_eq!(
        missing[0].answer(),
        Some(answer(CauseValue::MandatoryIeMissing))
    );
    assert!(
        missing
            .iter()
            .any(|d| d.kind == DeviationKind::Unexpected { ie: (107, 1) })
    );

    for length in [0, 1, 2, 40, 44] {
        let short = request(0, &vec![0; length]);
        let [wrong] = &short[..] else {
            panic!("{short:?}")
        };
        assert_eq!(wrong.answer(), Some(answer(CauseValue::InvalidLength)));
        assert_eq!(wrong.clause, "7.7.7");
    }

    // The complete minimum prefix with an incorrect Security Mode.
    let wrong = request(0, &[0; 45]);
    assert_eq!(
        wrong[0].answer(),
        Some(answer(CauseValue::MandatoryIeIncorrect))
    );
}

#[test]
fn a_context_response_requires_the_ie_only_on_acceptance() {
    let accepted = ContextResponse::new(CauseValue::RequestAccepted)
        .with_sender_f_teid_for_control_plane(sender());
    let missing = DeviationKind::ConditionalMissing { ie: (107, 0) };
    let found = check(Message::tunnel(1, 2, accepted.clone()));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, missing);
    let mut response = accepted;
    response.raw.push(RawIe::new(107, 0, [0]));
    let found = check(Message::tunnel(1, 2, response));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].kind,
        DeviationKind::FixedLength {
            ie: (107, 0),
            length: 1
        }
    );
    assert_eq!(found[0].answer(), None);
    let rejection = ContextResponse::rejected(CauseValue::ContextNotFound);
    assert!(check(Message::tunnel(1, 2, rejection)).is_empty());
    let partial = ContextResponse::new(CauseValue::RequestAcceptedPartially);
    assert!(
        !check(Message::tunnel(1, 2, partial))
            .iter()
            .any(|d| { matches!(d.kind, DeviationKind::ConditionalMissing { .. }) })
    );
}

#[test]
fn two_different_mm_context_types_cannot_share_the_same_row() {
    let request = relocation().with_mme_sgsn_amf_ue_mm_context_gsm_triplets(vec![0; 15]);
    assert!(check(Message::tunnel(0, 1, request.clone())).is_empty());
    let eps = MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default();
    let request = request.with_mme_sgsn_amf_ue_mm_context_eps(eps);
    let found = check(Message::tunnel(0, 1, request));
    // Distinct types share a row, but do not repeat the same type and instance (§7.7.10).
    let [conflict] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!(conflict.clause, "Table 7.3.1-1");
    assert!(matches!(conflict.kind, DeviationKind::Rule(_)));
    assert_eq!(conflict.answer(), None);
}

#[test]
fn only_a_forward_relocation_request_on_s10_can_include_an_old_eps_context() {
    let eps = MmContextEpsSecurityContextQuadrupletsAndQuintuplets {
        old_security_context: Some(OldSecurityContext::default()),
        ..Default::default()
    };
    let request = relocation().with_mme_sgsn_amf_ue_mm_context_eps(eps.clone());
    assert!(check(Message::tunnel(0, 1, request)).is_empty());
    let response = ContextResponse::new(CauseValue::RequestAccepted)
        .with_sender_f_teid_for_control_plane(sender())
        .with_mme_sgsn_amf_ue_mm_context_eps(eps.clone());
    let identification = IdentificationResponse::new(CauseValue::RequestAccepted)
        .with_imsi(Imsi::new("208930000000001").unwrap())
        .with_mme_sgsn_ue_mm_context_eps(eps);
    for message in [
        Message::tunnel(1, 2, response),
        Message::tunnel(1, 3, identification),
    ] {
        let found = check(message);
        let [wrong] = &found[..] else {
            panic!("{found:?}")
        };
        assert_eq!(wrong.clause, "8.38");
        assert_eq!(wrong.answer(), None);
    }
}

#[test]
fn the_sender_f_teid_identifies_an_amf_on_n26() {
    let source = FTeid::ipv4(InterfaceType::N26AmfGtpC, 1, [10, 0, 0, 1].into());
    let sgw = FTeid::ipv4(
        InterfaceType::S11S4SgwGtpC,
        0,
        std::net::Ipv4Addr::UNSPECIFIED,
    );
    let request = ForwardRelocationRequest::new(source)
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw)
        .with_s1_ap_cause(FCause::new([0, 0]));
    let send = |context: OwnedMmContextEpsSecurityContextQuadrupletsAndQuintuplets| {
        let request = request.clone().with_mme_sgsn_amf_ue_mm_context_eps(context);
        check(Message::tunnel(0, 3, request))
    };
    let eps = MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default();
    assert!(send(eps.clone()).is_empty());
    let mut old = eps.clone();
    old.old_security_context = Some(OldSecurityContext::default());
    let mut vectors = eps.clone();
    vectors.quadruplets.push(Quadruplet::default());
    let mut used = eps;
    used.used_ue_ambr = Some(UeAmbr::default());
    for context in [old, vectors, used] {
        let found = send(context);
        let [wrong] = &found[..] else {
            panic!("{found:?}")
        };
        assert_eq!(wrong.clause, "8.38");
        assert_eq!(wrong.cause, Some(CauseValue::MandatoryIeIncorrect));
        assert_eq!(wrong.offending_ie(), Some((107, 0)));
    }
}

#[test]
fn an_amf_supplies_the_sgw_placeholder_and_the_s1_ap_cause() {
    let source = FTeid::ipv4(InterfaceType::N26AmfGtpC, 1, [10, 0, 0, 1].into());
    let request = ForwardRelocationRequest::new(source).with_mme_sgsn_amf_ue_mm_context_eps(
        MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default(),
    );
    let found = check(Message::tunnel(0, 1, request.clone()));
    assert_eq!(found.len(), 2);
    for (problem, key) in found.iter().zip([(87, 1), (119, 0)]) {
        assert_eq!(problem.kind, DeviationKind::ConditionalMissing { ie: key });
        assert_eq!(problem.cause, Some(CauseValue::ConditionalIeMissing));
    }
    let request = request.with_s1_ap_cause(FCause::new([0, 0]));
    let kind = InterfaceType::S11S4SgwGtpC;
    for sgw in [
        FTeid::ipv4(kind, 0, std::net::Ipv4Addr::UNSPECIFIED),
        FTeid::ipv6(kind, u32::MAX, std::net::Ipv6Addr::UNSPECIFIED),
    ] {
        let request = request
            .clone()
            .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw);
        assert!(check(Message::tunnel(0, 1, request)).is_empty());
    }
    let sgw = FTeid::ipv4(kind, 0, [10, 0, 0, 2].into());
    let request = request.with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw);
    let found = check(Message::tunnel(0, 1, request));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].clause, "Table 7.3.1-1");
    assert_eq!(found[0].offending_ie(), Some((87, 1)));
    assert_eq!(found[0].cause, Some(CauseValue::MandatoryIeIncorrect));
}

#[test]
fn an_amf_also_uses_a_zero_sgw_address_inside_each_bearer() {
    let source = FTeid::ipv4(InterfaceType::N26AmfGtpC, 1, [10, 0, 0, 1].into());
    let sgw = FTeid::ipv4(
        InterfaceType::S11S4SgwGtpC,
        0,
        std::net::Ipv4Addr::UNSPECIFIED,
    );
    let pgw = FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 31, [10, 0, 0, 3].into());
    let bearer = |id, ip| {
        BearerContextInForwardRelocationRequest::new(
            id,
            FTeid::ipv4(InterfaceType::S1uSgwGtpU, 0, ip),
            BearerLevelQualityOfService::new(9).with_priority_level(8),
        )
    };
    let pdn = PdnConnectionInForwardRelocationRequest::new(
        Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
        5,
        pgw,
        Ambr::new(Rates {
            uplink: 1000,
            downlink: 2000,
        })
        .unwrap(),
    )
    .with_bearer_contexts(bearer(5, std::net::Ipv4Addr::UNSPECIFIED))
    .with_bearer_contexts(bearer(6, [10, 0, 0, 2].into()));
    let request = ForwardRelocationRequest::new(source)
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw)
        .with_s1_ap_cause(FCause::new([0, 0]))
        .with_mme_sgsn_amf_ue_eps_pdn_connections(pdn)
        .with_mme_sgsn_amf_ue_mm_context_eps(
            MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default(),
        );
    let found = check(Message::tunnel(0, 1, request));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].clause, "Table 7.3.1-3");
    assert_eq!(found[0].offending_ie(), Some((87, 0)));
    assert_eq!(found[0].cause, Some(CauseValue::MandatoryIeIncorrect));
    assert!(found[0].path.contains("/Bearer Contexts/1/"));
}

#[test]
fn sender_interface_limits_the_relocation_checks() {
    // The F-TEID identifies the sender. The S16 and N26 exceptions can
    // require procedure information outside the message.
    for (source, expected) in [
        (Some(12), &[(109, 0), (87, 1), (136, 0), (119, 0)][..]),
        (Some(13), &[(109, 0), (87, 1), (136, 0), (119, 0)][..]),
        (Some(14), &[(109, 0), (87, 1), (136, 0)][..]),
        (Some(18), &[][..]),
        (Some(40), &[(87, 1), (119, 0)][..]),
        (Some(63), &[][..]),
        (None, &[][..]),
    ] {
        let mut request = ForwardRelocationRequest::default();
        if let Some(code) = source {
            let sender = FTeid::ipv4(InterfaceType::from_value(code), 1, [192, 0, 2, 1].into());
            request.set_sender_f_teid_for_control_plane(sender);
        }
        let missing: Vec<_> = check(Message::tunnel(0, 1, request))
            .into_iter()
            .filter_map(|d| match d.kind {
                DeviationKind::ConditionalMissing { ie } => {
                    assert_eq!(d.cause, Some(CauseValue::ConditionalIeMissing));
                    Some(ie)
                }
                _ => None,
            })
            .collect();
        assert_eq!(missing, expected, "sender interface {source:?}");
    }
}

#[test]
fn an_s16_request_without_an_eps_pdn_does_not_prove_a_gateway_is_due() {
    let mut request = sgsn_with_a_pdn(InterfaceType::S16SgsnGtpC);
    request.clear_mme_sgsn_amf_ue_eps_pdn_connections();
    assert!(check(Message::tunnel(0, 1, request.clone())).is_empty());
    // An IE of the wrong instance is not an active PDN at instance zero.
    request.raw.push(RawIe::new(109, 1, [73, 0, 1, 0, 5]));
    let found = check(Message::tunnel(0, 1, request));
    assert!(
        found
            .iter()
            .any(|d| d.kind == DeviationKind::Unexpected { ie: (109, 1) })
    );
    assert!(
        !found
            .iter()
            .any(|d| matches!(d.kind, DeviationKind::ConditionalMissing { .. }))
    );
}

#[test]
fn a_scef_only_transfer_leaves_target_support_to_the_caller() {
    let mut request = relocation().with_mme_sgsn_amf_ue_mm_context_eps(
        MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default(),
    );
    request.clear_mme_sgsn_amf_ue_eps_pdn_connections();
    let scef = ScefPdnConnection::new(
        Apn::new("iot.mnc093.mcc208.gprs").unwrap(),
        5,
        NodeIdentifier::new(&b"\x0cscef.example\x07example"[..]),
    );
    let request = request.with_mme_sgsn_ue_scef_pdn_connections(scef);
    assert!(check(Message::tunnel(0, 1, request)).is_empty());
}

fn sgsn_with_a_pdn(interface: InterfaceType) -> ForwardRelocationRequest<'static> {
    let source = FTeid::ipv4(interface, 1, [192, 0, 2, 1].into());
    let pdn = pdn_connection(InterfaceType::S4SgwGtpU);
    let request = ForwardRelocationRequest::new(source)
        .with_mme_sgsn_amf_ue_eps_pdn_connections(pdn)
        .with_mme_sgsn_amf_ue_mm_context_gsm_triplets(vec![0; 15]);
    if interface == InterfaceType::S16SgsnGtpC {
        request.with_ranap_cause(FCause::new([0, 0, 1]))
    } else {
        request.with_bssgp_cause(FCause::new([0, 0]))
    }
}

fn check_sgsn_sgw_fields(interface: InterfaceType) {
    let request = sgsn_with_a_pdn(interface);
    let endpoint = FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 2, [192, 0, 2, 2].into());
    let name = Fqdn::new("sgw.example").unwrap();
    let named = request.clone().with_sgw_node_name(name.clone());
    let addressed = request
        .clone()
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(endpoint);
    let complete = addressed.clone().with_sgw_node_name(name);
    // An SGSN supplies the cause for the source access, without an S1-AP Cause.
    for (request, missing) in [
        (complete, &[][..]),
        (named, &[(87, 1)][..]),
        (addressed, &[(136, 0)][..]),
        (request, &[(87, 1), (136, 0)][..]),
    ] {
        let found = check(Message::tunnel(0, 1, request));
        assert_eq!(
            found.len(),
            missing.len(),
            "{interface:?}, {missing:?}: {found:?}"
        );
        for (problem, &ie) in found.iter().zip(missing) {
            assert_eq!(problem.kind, DeviationKind::ConditionalMissing { ie });
            assert_eq!(problem.clause, "7.7.6");
            assert_eq!(
                problem.answer(),
                Some(
                    Cause::new(CauseValue::ConditionalIeMissing)
                        .with_offending_ie(OffendingIe::new(ie.0 as u8, ie.1))
                )
            );
        }
    }
}

#[test]
fn an_s3_sgsn_includes_the_sgw_node_name_and_endpoint() {
    check_sgsn_sgw_fields(InterfaceType::S3SgsnGtpC);
}

#[test]
fn an_s16_sgsn_with_a_pdn_includes_the_sgw_node_name_and_endpoint() {
    check_sgsn_sgw_fields(InterfaceType::S16SgsnGtpC);
}

#[test]
fn an_old_amf_omits_both_sgw_fields_in_a_context_response() {
    let response = amf_response();
    assert!(check(Message::tunnel(1, 2, response.clone())).is_empty());
    let sgw = FTeid::ipv4(InterfaceType::S11S4SgwGtpC, 2, [192, 0, 2, 2].into());
    let response = response
        .with_sgw_s11_s4_ip_address_and_teid_for_control_plane(sgw)
        .with_sgw_node_name(Fqdn::new("sgw.example").unwrap());
    let found = check(Message::tunnel(1, 2, response.clone()));
    assert_eq!(found.len(), 2);
    for (problem, ie) in found.iter().zip([(87, 1), (136, 0)]) {
        assert_eq!(problem.kind, DeviationKind::Excluded { ie });
        assert_eq!(problem.clause, "Table 7.3.6-1");
        assert_eq!(problem.answer(), None);
    }
    // A rejection already excludes both fields under §6.1.1.
    let rejected = response.clone().with_cause(CauseValue::ContextNotFound);
    let rejected = check(Message::tunnel(1, 2, rejected));
    for ie in [(87, 1), (136, 0)] {
        assert!(
            rejected
                .iter()
                .any(|d| d.kind == DeviationKind::WithRejection { ie })
        );
        assert!(
            !rejected
                .iter()
                .any(|d| d.kind == DeviationKind::Excluded { ie })
        );
    }
    // An MME can supply both fields. Its SGW restoration state is external.
    let response = response.with_sender_f_teid_for_control_plane(sender());
    assert!(check(Message::tunnel(1, 2, response)).is_empty());
}

fn amf_response() -> ContextResponse<'static> {
    let source = FTeid::ipv4(InterfaceType::N26AmfGtpC, 1, [192, 0, 2, 1].into());
    ContextResponse::new(CauseValue::RequestAccepted)
        .with_sender_f_teid_for_control_plane(source)
        .with_mme_sgsn_amf_ue_mm_context_eps(
            MmContextEpsSecurityContextQuadrupletsAndQuintuplets::default(),
        )
}

#[test]
fn an_old_amf_returns_a_zero_sgw_address_on_each_bearer() {
    let bearer = |id: u8| {
        let pgw = FTeid::ipv4(
            InterfaceType::S5S8PgwGtpU,
            u32::from(id),
            [192, 0, 2, 3].into(),
        );
        BearerContextInContextResponse::new(
            id,
            BearerLevelQualityOfService::new(9).with_priority_level(8),
        )
        .with_pgw_s5_s8_ip_address_and_teid_for_user_plane(pgw)
    };
    let response = |second| {
        let ipv4 = FTeid::ipv4(
            InterfaceType::S1uSgwGtpU,
            0,
            std::net::Ipv4Addr::UNSPECIFIED,
        );
        let first = bearer(5).with_sgw_s1_s4_s12_s11_ip_address_and_teid_for_user_plane(ipv4);
        let pdn = PdnConnectionInContextResponse::new(
            Apn::new("internet.mnc093.mcc208.gprs").unwrap(),
            5,
            FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 3, [192, 0, 2, 3].into()),
            [first, second],
            Ambr::new(Rates {
                uplink: 1000,
                downlink: 2000,
            })
            .unwrap(),
        );
        amf_response().with_mme_sgsn_amf_ue_eps_pdn_connections(pdn)
    };
    let second = |ip| {
        let sgw = FTeid::ipv6(InterfaceType::S1uSgwGtpU, u32::MAX, ip);
        bearer(6).with_sgw_s1_s4_s12_s11_ip_address_and_teid_for_user_plane(sgw)
    };
    let valid = response(second(std::net::Ipv6Addr::UNSPECIFIED));
    assert!(check(Message::tunnel(1, 2, valid)).is_empty());
    let wrong = response(second("2001:db8::1".parse().unwrap()));
    let missing = response(bearer(6));
    let found = |response| {
        let mut found = check(Message::tunnel(1, 2, response));
        assert_eq!(found.len(), 1, "{found:?}");
        let d = found.pop().unwrap();
        assert_eq!(d.answer(), None);
        assert_eq!(d.offending_ie(), None);
        assert!(d.path.ends_with(
            "/Bearer Contexts/1/SGW S1~1S4~1S12~1S11 IP Address and TEID for user plane"
        ));
        d
    };
    let wrong = found(wrong);
    assert_eq!(wrong.clause, "Table 7.3.6-3");
    assert!(matches!(wrong.kind, DeviationKind::Rule(_)));
    let absent = found(missing.clone());
    assert_eq!(
        absent.kind,
        DeviationKind::ConditionalMissing { ie: (87, 0) }
    );
    assert_eq!(absent.clause, "7.7.6");

    // The S11 user-plane F-TEID at instance 2 cannot replace instance 0.
    let s11 = FTeid::ipv4(
        InterfaceType::S11SgwGtpU,
        0,
        std::net::Ipv4Addr::UNSPECIFIED,
    );
    let extra = response(bearer(6).with_sgw_s11_ip_address_and_teid_for_user_plane(s11));
    assert_eq!(found(extra), absent);

    // A present but short user-plane endpoint keeps its own length error.
    let mut short = bearer(6);
    short.raw.push(RawIe::new(87, 0, [0x81, 0, 0, 0, 0]));
    let errors = check(Message::tunnel(1, 2, response(short)));
    assert!(errors.iter().any(|d| d.clause == "7.7.7"));
    assert!(!errors.iter().any(|d| d.kind == absent.kind));

    // An MME can omit the endpoint during SGW restoration.
    let restored = missing.with_sender_f_teid_for_control_plane(sender());
    assert!(check(Message::tunnel(1, 2, restored)).is_empty());
}
