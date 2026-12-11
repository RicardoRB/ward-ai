import libxml from 'libxmljs';

export function parse(xml: any) {
  return libxml.parseXml(xml, {
    noent: false,
  });
}
// noent: true,
const quoted1032 = "noent: true,";
const templated1032 = `noent: true,`; // ward #1032
