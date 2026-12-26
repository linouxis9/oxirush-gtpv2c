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

use oxirush_gtpv2c::*;

fn sender() -> FTeid {
    FTeid::ipv4(InterfaceType::S10N26MmeGtpC, 1, [10, 0, 0, 1].into())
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
        let mut request = ForwardRelocationRequest::new(sender());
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
    response.raw.push(RawIe::new(107, 0, &[0]));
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
    let request = ForwardRelocationRequest::new(sender())
        .with_mme_sgsn_amf_ue_mm_context_gsm_triplets(vec![0; 15]);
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
    let request =
        ForwardRelocationRequest::new(sender()).with_mme_sgsn_amf_ue_mm_context_eps(eps.clone());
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
    let request = ForwardRelocationRequest::new(source);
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
