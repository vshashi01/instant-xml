use instant_xml::de::Node;
use instant_xml::{Deserializer, Error, FromXml, Id, Kind, from_str};

/// Reads `<p v=".."/>` children of `<list>` by scanning `remaining_input()` up to the first child
/// that is not a plain `<p .../>`, then reads the rest node by node.
#[derive(Debug, PartialEq, Default)]
struct List {
    scanned: Vec<String>,
    read: Vec<String>,
    kind: Option<String>,
}

fn scan(text: &str) -> (Vec<String>, usize) {
    let mut values = Vec::new();
    let mut used = 0;
    let mut rest = text;
    while let Some(entry) = rest.strip_prefix(r#"<p v=""#) {
        let Some(end) = entry.find('"') else { break };
        if !entry[end..].starts_with(r#""/>"#) || entry[..end].contains('&') {
            break;
        }
        values.push(entry[..end].to_owned());
        let length = 6 + end + 3;
        used += length;
        rest = &rest[length..];
    }
    (values, used)
}

impl<'xml> FromXml<'xml> for List {
    fn matches(id: Id<'_>, _: Option<Id<'_>>) -> bool {
        id == Id {
            ns: "Foo",
            name: "list",
        }
    }

    fn deserialize<'cx>(
        into: &mut Self::Accumulator,
        _: &'static str,
        de: &mut Deserializer<'cx, 'xml>,
    ) -> Result<(), Error> {
        let mut list = Self::default();
        assert_eq!(de.element_prefix(), None);
        if let Some(text) = de.remaining_input() {
            let (values, used) = scan(text);
            list.scanned = values;
            de.skip_input(used);
        }
        while let Some(node) = de.next() {
            match node? {
                Node::Attribute(attr) => list.kind = Some(attr.value.into_owned()),
                Node::Open(element) => {
                    let mut nested = de.nested(element);
                    for node in nested.by_ref() {
                        if let Node::Attribute(attr) = node? {
                            list.read.push(attr.value.into_owned());
                        }
                    }
                }
                _ => {}
            }
        }
        *into = Some(list);
        Ok(())
    }

    type Accumulator = Option<Self>;
    const KIND: Kind = Kind::Element;
}

#[derive(Debug, PartialEq, FromXml)]
#[xml(rename = "doc", ns("Foo", BAZ = "BAZ"))]
struct Doc {
    list: List,
    after: String,
    #[xml(ns("BAZ"))]
    tail: Tail,
}

#[derive(Debug, PartialEq, FromXml)]
#[xml(rename = "tail", ns("BAZ"))]
struct Tail {
    #[xml(attribute)]
    n: u32,
}

#[test]
fn skipped_input_is_not_tokenized_and_reading_goes_on() {
    let xml = r#"<doc xmlns="Foo" xmlns:BAZ="BAZ"><list kind="x"><p v="a"/><p v="b"/><p v="c &amp; d"></p><p v="e"/></list><after>ok</after><BAZ:tail n="7"/></doc>"#;
    let doc = from_str::<Doc>(xml).unwrap();
    assert_eq!(
        doc.list,
        List {
            scanned: vec!["a".into(), "b".into()],
            read: vec!["c & d".into(), "e".into()],
            kind: Some("x".into()),
        }
    );
    assert_eq!(doc.after, "ok");
    assert_eq!(doc.tail, Tail { n: 7 });
}

#[test]
fn everything_skipped_up_to_the_end_tag() {
    let xml = r#"<doc xmlns="Foo" xmlns:BAZ="BAZ"><list><p v="a"/><p v="b"/></list><after>ok</after><BAZ:tail n="1"/></doc>"#;
    let doc = from_str::<Doc>(xml).unwrap();
    assert_eq!(doc.list.scanned, vec!["a".to_owned(), "b".to_owned()]);
    assert!(doc.list.read.is_empty());
    assert_eq!(doc.tail, Tail { n: 1 });
}

#[test]
fn empty_element_has_no_remaining_input() {
    let xml = r#"<doc xmlns="Foo" xmlns:BAZ="BAZ"><list/><after>ok</after><BAZ:tail n="1"/></doc>"#;
    let doc = from_str::<Doc>(xml).unwrap();
    assert_eq!(doc.list, List::default());
    assert_eq!(doc.after, "ok");
}
