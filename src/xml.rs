// SPDX-License-Identifier: BSL-1.0
//! A small XML tree which is written the way .NET's indenting `XmlWriter` writes one.

use quick_xml::Reader;
use quick_xml::escape::{resolve_xml_entity, unescape};
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>";
const NEW_LINE: &str = "\r\n";
const INDENT: &str = "\t";

#[derive(Debug, Error)]
pub enum XmlError {
	#[error("the XML is malformed")]
	Malformed(#[from] quick_xml::Error),
	#[error("the XML has an invalid attribute")]
	Attribute(#[from] quick_xml::events::attributes::AttrError),
	#[error("the XML has an invalid escape sequence")]
	Escape(#[from] quick_xml::escape::EscapeError),
	#[error("the XML is not valid UTF-8")]
	Encoding(#[from] std::str::Utf8Error),
	#[error("the XML refers to the unknown entity `{0}`")]
	UnknownEntity(String),
	#[error("the XML does not have exactly one root element")]
	Root,
	#[error("the XML ends before the element `{0}` does")]
	Unclosed(String),
	#[error("the XML has a document type, which is not supported")]
	DocumentType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
	Element(Element),
	Text(String),
	CData(String),
	Comment(String),
	ProcessingInstruction(String),
}

impl Node {
	#[must_use]
	pub fn as_element(&self) -> Option<&Element> {
		match self {
			Self::Element(element) => Some(element),
			_ => None,
		}
	}

	pub fn as_element_mut(&mut self) -> Option<&mut Element> {
		match self {
			Self::Element(element) => Some(element),
			_ => None,
		}
	}
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
	pub name: String,
	pub attributes: Vec<(String, String)>,
	pub children: Vec<Node>,
	/// Whether an element without children is written as `<a />` rather than `<a></a>`.
	pub self_closing: bool,
}

impl Element {
	#[must_use]
	pub fn attribute(&self, name: &str) -> Option<&str> {
		self.attributes
			.iter()
			.find(|(key, _)| key == name)
			.map(|(_, value)| value.as_str())
	}

	pub fn attribute_mut(&mut self, name: &str) -> Option<&mut String> {
		self.attributes
			.iter_mut()
			.find(|(key, _)| key == name)
			.map(|(_, value)| value)
	}

	pub fn set_attribute(&mut self, name: &str, value: String) {
		match self.attribute_mut(name) {
			Some(existing) => *existing = value,
			None => self.attributes.push((name.to_owned(), value)),
		}
	}

	pub fn elements(&self) -> impl Iterator<Item = &Self> {
		self.children.iter().filter_map(Node::as_element)
	}

	pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Self> {
		self.children.iter_mut().filter_map(Node::as_element_mut)
	}

	fn from_tag(tag: &BytesStart<'_>, self_closing: bool) -> Result<Self, XmlError> {
		let attributes = tag
			.attributes()
			.map(|attribute| {
				let attribute = attribute?;
				Ok((
					attribute.key.as_ref().to_owned(),
					unescape(&attribute.value)?.into_owned(),
				))
			})
			.collect::<Result<_, XmlError>>()?;
		Ok(Self {
			name: tag.name().as_ref().to_owned(),
			attributes,
			children: Vec::new(),
			self_closing,
		})
	}
}

/// A parsed document. Whitespace between elements is not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
	pub nodes: Vec<Node>,
}

#[derive(Default)]
struct TreeBuilder {
	document: Vec<Node>,
	open: Vec<Element>,
	text: String,
	text_is_significant: bool,
}

impl TreeBuilder {
	fn push(&mut self, node: Node) -> Result<(), XmlError> {
		self.flush_text()?;
		self.append(node);
		Ok(())
	}

	fn append(&mut self, node: Node) {
		match self.open.last_mut() {
			Some(parent) => parent.children.push(node),
			None => self.document.push(node),
		}
	}

	fn flush_text(&mut self) -> Result<(), XmlError> {
		let text = std::mem::take(&mut self.text);
		if std::mem::take(&mut self.text_is_significant) {
			if self.open.is_empty() {
				return Err(XmlError::Root);
			}
			self.append(Node::Text(text));
		}
		Ok(())
	}

	fn add_text(&mut self, text: &str) {
		self.text_is_significant |= text.contains(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'));
		self.text.push_str(text);
	}
}

impl Document {
	/// Parses a UTF-8 document.
	///
	/// # Errors
	/// Fails if the document is not well-formed, or declares a document type.
	pub fn parse(bytes: &[u8]) -> Result<Self, XmlError> {
		let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes))?;
		let mut reader = Reader::from_str(text);
		reader.config_mut().check_comments = true;
		let mut tree = TreeBuilder::default();

		loop {
			match reader.read_event()? {
				Event::Start(tag) => {
					tree.flush_text()?;
					tree.open.push(Element::from_tag(&tag, false)?);
				}
				Event::Empty(tag) => tree.push(Node::Element(Element::from_tag(&tag, true)?))?,
				Event::End(_) => {
					tree.flush_text()?;
					if let Some(element) = tree.open.pop() {
						tree.append(Node::Element(element));
					}
				}
				Event::Text(text) => tree.add_text(&text),
				Event::GeneralRef(reference) => {
					let name: &str = &reference;
					let unknown = || XmlError::UnknownEntity(name.to_owned());
					match reference.resolve_char_ref()? {
						Some(character) => {
							tree.add_text(character.encode_utf8(&mut [0; 4]));
							// .NET takes an escaped carriage return to be text, unlike other whitespace.
							tree.text_is_significant |= character == '\r';
						}
						None => tree.add_text(resolve_xml_entity(name).ok_or_else(unknown)?),
					}
				}
				Event::CData(data) => tree.push(Node::CData(data.to_string()))?,
				Event::Comment(comment) => {
					tree.push(Node::Comment(comment.to_string()))?;
				}
				Event::PI(instruction) => {
					tree.push(Node::ProcessingInstruction(instruction.to_string()))?;
				}
				Event::Decl(_) => {}
				Event::DocType(_) => return Err(XmlError::DocumentType),
				Event::Eof => break,
			}
		}
		tree.flush_text()?;
		if let Some(element) = tree.open.pop() {
			return Err(XmlError::Unclosed(element.name));
		}
		let roots = tree.document.iter().filter_map(Node::as_element).count();
		if roots == 1 {
			Ok(Self {
				nodes: tree.document,
			})
		} else {
			Err(XmlError::Root)
		}
	}

	pub fn root(&self) -> Option<&Element> {
		self.nodes.iter().find_map(Node::as_element)
	}

	pub fn root_mut(&mut self) -> Option<&mut Element> {
		self.nodes.iter_mut().find_map(Node::as_element_mut)
	}

	/// Serialises the document, indented with tabs and with CRLF line endings.
	#[must_use]
	pub fn to_xml(&self) -> String {
		let mut output = String::from(DECLARATION);
		write_nodes(&mut output, &self.nodes, 0, false);
		output
	}
}

fn write_indent(output: &mut String, depth: usize) {
	output.push_str(NEW_LINE);
	for _ in 0..depth {
		output.push_str(INDENT);
	}
}

/// Returns whether text was among the nodes, after which nothing in the parent is indented.
fn write_nodes(output: &mut String, nodes: &[Node], depth: usize, mut mixed: bool) -> bool {
	for node in nodes {
		if matches!(node, Node::Text(_) | Node::CData(_)) {
			mixed = true;
		} else if !mixed {
			write_indent(output, depth);
		}
		match node {
			Node::Element(element) => write_element(output, element, depth, mixed),
			Node::Text(text) => write_text(output, text),
			Node::CData(data) => write_delimited(output, "<![CDATA[", data, "]]>"),
			Node::Comment(comment) => write_delimited(output, "<!--", comment, "-->"),
			Node::ProcessingInstruction(instruction) => {
				write_delimited(output, "<?", instruction, "?>")
			}
		}
	}
	mixed
}

fn write_element(output: &mut String, element: &Element, depth: usize, mixed: bool) {
	output.push('<');
	output.push_str(&element.name);
	for (name, value) in &element.attributes {
		output.push(' ');
		output.push_str(name);
		output.push_str("=\"");
		write_attribute_value(output, value);
		output.push('"');
	}
	if element.children.is_empty() && element.self_closing {
		output.push_str(" />");
		return;
	}
	output.push('>');
	let mixed = write_nodes(output, &element.children, depth + 1, mixed);
	if !mixed && !element.children.is_empty() {
		write_indent(output, depth);
	}
	output.push_str("</");
	output.push_str(&element.name);
	output.push('>');
}

fn write_attribute_value(output: &mut String, value: &str) {
	for character in value.chars() {
		match character {
			'&' => output.push_str("&amp;"),
			'<' => output.push_str("&lt;"),
			'>' => output.push_str("&gt;"),
			'"' => output.push_str("&quot;"),
			'\t' => output.push_str("&#x9;"),
			'\n' => output.push_str("&#xA;"),
			'\r' => output.push_str("&#xD;"),
			_ => output.push(character),
		}
	}
}

fn write_text(output: &mut String, text: &str) {
	write_with_new_lines(output, text, |output, character| match character {
		'&' => output.push_str("&amp;"),
		'<' => output.push_str("&lt;"),
		'>' => output.push_str("&gt;"),
		_ => output.push(character),
	});
}

fn write_delimited(output: &mut String, start: &str, content: &str, end: &str) {
	output.push_str(start);
	write_with_new_lines(output, content, String::push);
	output.push_str(end);
}

fn write_with_new_lines(output: &mut String, text: &str, write: impl Fn(&mut String, char)) {
	let mut characters = text.chars().peekable();
	while let Some(character) = characters.next() {
		match character {
			'\r' => {
				characters.next_if_eq(&'\n');
				output.push_str(NEW_LINE);
			}
			'\n' => output.push_str(NEW_LINE),
			_ => write(output, character),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn rewrite(xml: &str) -> String {
		let written = Document::parse(xml.as_bytes()).unwrap().to_xml();
		written.strip_prefix(DECLARATION).unwrap().to_owned()
	}

	#[test]
	fn indents_nested_elements() {
		assert_eq!(
			rewrite("\u{FEFF}<?xml version=\"1.0\"?><a><b x='1'/><c></c><!--d--><?e f?></a>"),
			"\r\n<a>\r\n\t<b x=\"1\" />\r\n\t<c></c>\r\n\t<!--d-->\r\n\t<?e f?>\r\n</a>"
		);
	}

	#[test]
	fn does_not_indent_after_text() {
		assert_eq!(
			rewrite("<a><b/>x &amp;\n<b><c/></b><![CDATA[<]]></a>"),
			"\r\n<a>\r\n\t<b />x &amp;\r\n<b><c /></b><![CDATA[<]]></a>"
		);
	}

	#[test]
	fn escapes_attribute_values() {
		assert_eq!(
			rewrite("<a b='&lt;&gt;&amp;\"&apos;&#9;&#10;&#13;'/>"),
			"\r\n<a b=\"&lt;&gt;&amp;&quot;'&#x9;&#xA;&#xD;\" />"
		);
	}

	#[test]
	fn drops_whitespace_between_elements() {
		assert_eq!(
			rewrite("<a>\n  <b> &#x20;</b>\n</a>\n"),
			"\r\n<a>\r\n\t<b></b>\r\n</a>"
		);
	}

	#[test]
	fn keeps_escaped_carriage_returns() {
		assert_eq!(rewrite("<a> &#13;</a>"), "\r\n<a> \r\n</a>");
	}

	#[test]
	fn sets_new_and_existing_attributes() {
		let mut element = Element::default();
		element.set_attribute("a", "1".into());
		element.set_attribute("a", "2".into());

		assert_eq!(element.attributes, [("a".to_owned(), "2".to_owned())]);
	}

	#[test]
	fn rejects_documents_that_are_not_well_formed() {
		for xml in [
			"",
			"<a>",
			"<a></b>",
			"</a>",
			"<a/><b/>",
			"<a/>x",
			"<a b=1/>",
			"<a b='1' b='2'/>",
			"<a>&b;</a>",
			"<a b='&c;'/>",
			"<!DOCTYPE a><a/>",
		] {
			assert!(
				Document::parse(xml.as_bytes()).is_err(),
				"{xml} was accepted"
			);
		}
	}
}
