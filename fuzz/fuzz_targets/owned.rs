#![no_main]
//! decode_owned equals decode then into_owned, encodes back, and the tree agrees.
use libfuzzer_sys::fuzz_target;
use oxirush_gtpv2c::{Message, OwnedMessage};

fuzz_target!(|octets: &[u8]| {
    let borrowed = Message::decode(octets);
    let owned: Result<OwnedMessage, _> = Message::decode_owned(octets);
    match (&borrowed, &owned) {
        (Ok(b), Ok(o)) => {
            let made: OwnedMessage = b.clone().into_owned();
            assert_eq!(&made, o, "decode_owned != decode.into_owned");
            assert_eq!(b, o);
            assert_eq!(o.encode().expect("owned encodes"), octets, "owned encode");
            assert_eq!(made.encode().unwrap(), octets, "into_owned encode");
            assert_eq!(b.to_tree(), o.to_tree(), "tree");
            assert_eq!(format!("{b:?} {b}"), format!("{o:?} {o}"), "debug");
            let again = OwnedMessage::from_tree(&o.to_tree()).expect("from_tree");
            // A tree brings the IEs of a row together: the tree is the contract.
            assert_eq!(again.to_tree(), o.to_tree(), "from_tree");
            assert_eq!(b.check(), o.check(), "check");
        }
        (Err(eb), Err(eo)) => assert_eq!(format!("{eb:?}"), format!("{eo:?}")),
        _ => panic!(
            "decode {:?} and decode_owned {:?} disagree",
            borrowed.is_ok(),
            owned.is_ok()
        ),
    }
});
