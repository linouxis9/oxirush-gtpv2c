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

//! Signal values that a peer uses during bearer setup, mobility and load control.

use oxirush_gtpv2c::identity::{EpsBearerId, Pti, Rates};
use oxirush_gtpv2c::*;

#[test]
fn the_procedure_transaction_id_reserves_255() {
    for value in [0, 1, 254, 255] {
        let wire = [value];
        let pti = ProcedureTransactionId::decode(&wire).unwrap();
        let found = pti.deviations();
        if value == 255 {
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].kind, DeviationKind::ReservedValue { value: 255 });
        } else {
            assert!(found.is_empty());
        }
    }
}

#[test]
fn a_metric_over_100_is_read_as_zero() {
    for value in [0, 1, 100, 101, 255] {
        let wire = [value];
        let metric = Metric::decode(&wire).unwrap();
        let found = metric.deviations();
        if value > 100 {
            assert_eq!(found.len(), 1);
            assert_eq!(
                found[0].kind,
                DeviationKind::ReadAs {
                    value: value.into(),
                    read: 0
                }
            );
        } else {
            assert!(found.is_empty());
        }
        let mut encoded = Vec::new();
        metric.encode(&mut encoded).unwrap();
        assert_eq!(encoded, wire);
    }
}

#[test]
fn rfsp_is_a_two_octet_index_from_one_to_256() {
    for number in [0u16, 1, 255, 256, 257] {
        let wire = number.to_be_bytes();
        let index = RfspIndex::decode(&wire).unwrap();
        assert_eq!(index.deviations().is_empty(), (1..=256).contains(&number));
    }
}

#[cfg(feature = "tree")]
#[test]
fn a_guti_has_a_plmn_group_code_and_m_tmsi() {
    let mme = identity::Gummei::new(identity::Plmn::new("208", "93").unwrap(), 2, 1);
    let identity = identity::GutiEps::new(mme, 0x1234_5678);
    let nas = identity.to_nas_octets();
    // GTPv2-C starts with the PLMN. The first octet of the NAS identity is its type.
    let wire = &nas[1..];
    let guti = Guti::decode(wire).unwrap();
    let value = tree::Tree::to_tree(&guti);
    assert_eq!(value["PLMN"].as_str(), Some("208-93"));
    assert_eq!(value["MME Group ID"].as_u64(), Some(2));
    assert_eq!(value["MME Code"].as_u64(), Some(1));
    assert_eq!(value["M-TMSI"].as_u64(), Some(0x1234_5678));
    let mut encoded = Vec::new();
    guti.encode(&mut encoded).unwrap();
    assert_eq!(encoded, wire);
    assert!(Guti::decode(&wire[..9]).is_none());
}

#[cfg(feature = "tree")]
#[test]
fn flow_qos_has_the_rates_of_bearer_qos_without_arp() {
    let bearer = BearerLevelQualityOfService::new(1)
        .with_priority_level(7)
        .with_maximum_bitrates(Rates {
            uplink: 0x01_2345_6789,
            downlink: 0xff_ffff_ffff,
        })
        .with_guaranteed_bitrates(Rates {
            uplink: 128,
            downlink: 256,
        });
    let mut wire = Vec::new();
    bearer.encode(&mut wire).unwrap();
    let flow = FlowQualityOfService::decode(&wire[1..]).unwrap();
    let value = tree::Tree::to_tree(&flow);
    assert_eq!(value["Label (QCI)"].as_u64(), Some(1));
    assert_eq!(
        value["Maximum bit rate for uplink"].as_u64(),
        Some(0x01_2345_6789)
    );
    assert_eq!(
        value["Maximum bit rate for downlink"].as_u64(),
        Some(0xff_ffff_ffff)
    );
    assert_eq!(value["Guaranteed bit rate for uplink"].as_u64(), Some(128));
    assert_eq!(
        value["Guaranteed bit rate for downlink"].as_u64(),
        Some(256)
    );
    let mut encoded = Vec::new();
    flow.encode(&mut encoded).unwrap();
    assert_eq!(encoded, wire[1..]);
    assert!(FlowQualityOfService::decode(&wire[1..21]).is_none());
}

#[test]
fn the_context_request_uses_the_complete_eps_identity() {
    let mme = identity::Gummei::new(identity::Plmn::new("208", "93").unwrap(), 2, 1);
    let identity = identity::GutiEps::new(mme, 0x1234_5678);
    let request = ContextRequest::default()
        .with_guti(identity)
        .with_hop_counter(3);
    let wire = Message::tunnel(0, 7, request).encode().unwrap();
    let message = Message::decode(&wire).unwrap();
    let request = message.body::<ContextRequest>().unwrap();
    assert_eq!(request.guti().unwrap().identity(), Some(identity));
    assert_eq!(request.hop_counter().unwrap(), 3);
    let invalid = Guti::decode(&[0xff; 10]).unwrap();
    assert!(invalid.identity().is_none());
    assert_eq!(invalid.deviations().len(), 1);
    let long = Guti::decode(&[0; 11]).unwrap();
    assert!(long.identity().is_none());
    assert_eq!(long.deviations().len(), 1);
}

#[test]
fn an_ambr_has_32_bits_for_each_rate() {
    let rates = |uplink, downlink| Ambr::new(Rates { uplink, downlink });
    let ambr = rates(1, u64::from(u32::MAX)).unwrap();
    assert_eq!((ambr.uplink, ambr.downlink), (1, u32::MAX));
    let error = rates(1 << 32, 1).unwrap_err().to_string();
    assert_eq!(
        error,
        "invalid AMBR: APN-AMBR for uplink is too large to encode"
    );
}

#[test]
fn a_bearer_resource_command_carries_a_pti_and_flow_rates() {
    let qos = FlowQualityOfService::new(1)
        .with_maximum_bitrates(Rates {
            uplink: 48,
            downlink: 96,
        })
        .with_guaranteed_bitrates(Rates {
            uplink: 12,
            downlink: 24,
        });
    let request = BearerResourceCommand::new(EpsBearerId(5), Pti(23))
        .with_flow_quality_of_service(qos.clone());
    let wire = Message::tunnel(1, 0x80_0001, request).encode().unwrap();
    let message = Message::decode(&wire).unwrap();
    let request = message.body::<BearerResourceCommand>().unwrap();
    assert_eq!(request.procedure_transaction_id().unwrap(), 23);
    assert_eq!(request.flow_quality_of_service().unwrap(), &qos);
}

#[test]
fn load_control_has_its_own_32_bit_sequence_number() {
    let load = ApnLoadControlInformation::new(0x1234_5678, Percent(101));
    let request = ModifyBearerResponse::new(CauseValue::RequestAccepted)
        .with_pgw_node_level_load_control_information(load);
    let wire = Message::tunnel(1, 7, request).encode().unwrap();
    let message = Message::decode(&wire).unwrap();
    assert_eq!(message.header.sequence, 7);
    let response = message.body::<ModifyBearerResponse>().unwrap();
    let load = response.pgw_node_level_load_control_information().unwrap();
    assert_eq!(load.load_control_sequence_number().unwrap(), 0x1234_5678);
    assert_eq!(load.load_metric().unwrap().effective(), 0);
    assert_eq!(message.encode().unwrap(), wire);
}

#[test]
fn timestamps_and_timers_keep_their_widths_and_extension_octets() {
    let wire = [0x12, 0x34, 0x56, 0x78, 0xaa];
    let uli = UliTimestamp::decode(&wire).unwrap();
    let twan = TwanIdentifierTimestamp::decode(&wire).unwrap();
    assert_eq!(uli.value, 0x1234_5678);
    assert_eq!(uli.value, twan.value);
    assert_eq!(&uli.extra[..], &[0xaa]);
    assert_eq!(uli.extra, twan.extra);
    let timer = TimerInSeconds::new(U24(0x12_3456));
    let mut encoded = Vec::new();
    timer.encode(&mut encoded).unwrap();
    assert_eq!(encoded, wire[..3]);
    assert!(
        TimerInSeconds::new(U24(1 << 24))
            .encode(&mut encoded)
            .is_err()
    );
}

#[test]
fn the_guti_and_plmn_id_place_a_three_digit_mnc_differently() {
    // MNC digit 3 is in octet 6 of the GUTI (§8.47) and octet 7 of the PLMN ID (§8.50).
    let guti = [0x13, 0x00, 0x14, 0, 2, 1, 0x12, 0x34, 0x56, 0x78];
    let plmn_id = [0x13, 0x40, 0x01];
    let plmn = identity::Plmn::new("310", "410").unwrap();
    let identity = identity::GutiEps::new(identity::Gummei::new(plmn, 2, 1), 0x1234_5678);
    assert_eq!(Guti::decode(&guti).unwrap().identity(), Some(identity));
    assert_eq!(PlmnId::decode(&plmn_id).unwrap().plmn(), Some(plmn));
    let mut encoded = Vec::new();
    Guti::from(identity).encode(&mut encoded).unwrap();
    assert_eq!(encoded, guti);
    encoded.clear();
    PlmnId::from(plmn).encode(&mut encoded).unwrap();
    assert_eq!(encoded, plmn_id);
}

#[test]
fn the_pgw_control_plane_endpoint_has_one_name_in_both_messages() {
    let pgw = FTeid::ipv4(InterfaceType::S5S8PgwGtpC, 0, [192, 0, 2, 3].into());
    let request = CreateSessionRequest::default().with_pgw_control_plane_f_teid(pgw.clone());
    assert_eq!(request.pgw_control_plane_f_teid().unwrap(), &pgw);
    let mut response = CreateSessionResponse::default().with_pgw_control_plane_f_teid(pgw);
    response.pgw_control_plane_f_teid.as_mut().unwrap().teid = 31;
    let message = Message::tunnel(11, 1, response);
    let wire = message.encode().unwrap();
    let message = Message::decode(&wire).unwrap();
    let response = message.body::<CreateSessionResponse>().unwrap();
    assert_eq!(response.pgw_control_plane_f_teid().unwrap().teid, 31);
    assert_eq!(request.pgw_control_plane_f_teid().unwrap().teid, 0);
}

#[test]
fn arp_priority_starts_at_one_in_both_ie_layouts() {
    // TS 29.212 §5.3.45 defines 1 to 15. PCI and PVI are independent.
    for pl in [0, 1, 8, 15] {
        let wire = [pl << 2 | 0x41];
        let arp = Arp::decode(&wire).unwrap();
        let bearer = BearerLevelQualityOfService::new(9).with_priority_level(pl);
        for (found, clause) in [(arp.deviations(), "8.86"), (bearer.deviations(), "8.15")] {
            if pl == 0 {
                assert_eq!(found.len(), 1);
                assert_eq!(found[0].clause, clause);
                assert!(matches!(found[0].kind, DeviationKind::Rule(_)));
            } else {
                assert!(found.is_empty());
            }
        }
        let mut encoded = Vec::new();
        arp.encode(&mut encoded).unwrap();
        assert_eq!(encoded, wire);
    }
}
