//! Europe PMC, the register of medicine and biology: abstracts, and where free copies are.
use super::matching::plain;
use super::net::{Service, escape};
use paperthread_core::Result;
use paperthread_core::cited::Found;

const REGISTER: Service = Service { address: "https://www.ebi.ac.uk", pause: 200 };
/// The open part of PubMed Central, where programs may fetch papers.
const ARCHIVE: Service = Service { address: "https://pmc-oa-opendata.s3.amazonaws.com", pause: 100 };

pub fn add(found: &mut Found) -> Result<()> {
    let Some(doi) = &found.doi else { return Ok(()) };
    let query = escape(&format!("DOI:\"{doi}\""));
    let path = format!("/europepmc/webservices/rest/search?resultType=core&format=json&query={query}");
    let answer = REGISTER.ask_json(&path)?.unwrap_or_default();
    let known = &answer["resultList"]["result"][0];
    if found.summary.is_empty() {
        found.summary = plain(known["abstractText"].as_str().unwrap_or_default());
    }
    if let Some(id) = known["pmcid"].as_str() {
        found.free.extend(archived(id)?);
    }
    let copies = known["fullTextUrlList"]["fullTextUrl"].as_array().into_iter().flatten();
    let free = copies.filter(|c| c["documentStyle"] == "pdf" && c["availabilityCode"] != "S"); // S: subscribers only
    found.free.extend(free.filter_map(|c| c["url"].as_str()).map(Into::into));
    Ok(())
}

/// The page of an article at PubMed Central, which shows it to a reader and names its PDF. Europe PMC keeps an address
/// for the PDF of every article, but often answers there that it has none.
pub fn article(copy: &str) -> Option<String> {
    let id = copy.strip_prefix("https://europepmc.org/articles/")?.split('?').next()?;
    Some(format!("https://pmc.ncbi.nlm.nih.gov/articles/{}/", id.to_uppercase()))
}

/// The PDF in the archive.
fn archived(id: &str) -> Result<Option<String>> {
    let Some(bytes) = ARCHIVE.ask(&format!("/?list-type=2&max-keys=200&prefix={id}."), "*/*")? else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes);
    let keys = text.split("<Key>").skip(1).filter_map(|part| part.split("</Key>").next());
    // the main file bears the name of its folder, others are supplements
    let main = |key: &&str| key.split_once('/').is_some_and(|(folder, file)| file == format!("{folder}.pdf"));
    Ok(keys.filter(main).last().map(|key| ARCHIVE.at(&format!("/{key}"))))
}
