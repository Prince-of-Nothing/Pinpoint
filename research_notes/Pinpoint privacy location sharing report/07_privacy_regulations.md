# Privacy Regulations for Location-Sharing Applications (GDPR, CCPA/CPRA, and Related Frameworks)

Scope: legal requirements that apply to the collection, use, retention, sharing, and cross-border transfer of location data by consumer location-sharing apps. Sources are primary regulation text (GDPR via gdpr-info.eu reproductions of Regulation (EU) 2016/679), European Commission adequacy decisions, CCPA/CPRA statute and California Privacy Protection Agency (CPPA) guidance, UK ICO guidance (mirrors EU GDPR rights), and secondary commentary where primary text was not directly fetched. ICO pages cited below are UK GDPR guidance; the underlying rights (Arts. 15–22 GDPR) are substantively identical under the EU GDPR.

---

## Key Question 1: What are the key GDPR requirements for location data (lawful basis, consent, data minimization, purpose limitation, storage limitation)?

### Takeaway
Location data that can identify a person is personal data under the GDPR and may only be processed on a valid lawful basis (most commonly consent for location-sharing features), subject to purpose limitation, data minimization, and storage limitation; consent must be freely given, specific, informed, unambiguous, demonstrable, and as easy to withdraw as to give, and cannot be made a condition of service unless necessary for that service.

### Cited Findings
- Location data is personal data under the GDPR where it can be used to identify a person; the GDPR applies to app providers collecting location data from the device on that basis — [Fox Williams, "The use of location data by mobile apps post-GDPR"](https://www.foxwilliams.com/2018/10/19/the-use-of-location-data-by-mobile-apps-post-gdpr/); GDPR definition of personal data — [gdpr-info.eu, Art. 4 GDPR (Definitions)](https://gdpr-info.eu/art-4-gdpr/)
- GDPR processing principles (Art. 5(1)): lawfulness, fairness and transparency; purpose limitation (specified, explicit, legitimate purposes; no incompatible further processing); data minimization (adequate, relevant, limited to what is necessary); storage limitation (kept identifiable no longer than necessary); integrity and confidentiality; accountability (Art. 5(2)) — [gdpr-info.eu, Art. 5 GDPR](https://gdpr-info.eu/art-5-gdpr/)
- Six lawful bases (Art. 6(1)): (a) consent, (b) performance of a contract, (c) legal obligation, (d) vital interests, (e) public task, (f) legitimate interests (not available to public authorities for their tasks); further-processing compatibility test at Art. 6(4) — [gdpr-info.eu, Art. 6 GDPR](https://gdpr-info.eu/art-6-gdpr/)
- Conditions for consent (Art. 7): controller must be able to demonstrate consent; consent requests must be clearly distinguishable, in intelligible and plain language; data subject has the right to withdraw consent at any time, as easy to withdraw as to give, and must be informed of that right beforehand; consent is not freely given where performance of a contract is conditional on consent to processing not necessary for that contract (Art. 7(4)) — [gdpr-info.eu, Art. 7 GDPR](https://gdpr-info.eu/art-7-gdpr/)
- EDPB consent standard: valid consent must be freely given, specific, informed, and unambiguous; pre-ticked opt-in boxes do not constitute valid consent — [Sunbytes, "GDPR compliance for mobile apps" (citing EDPB consent guidelines)](https://sunbytes.io/blog/software-development/gdpr-compliance-for-mobile-apps/); ICO guide to lawful bases (Art. 6) — [ico.org.uk, "A guide to lawful basis"](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/lawful-basis/a-guide-to-lawful-basis/)
- Location data minimization in practice: apps should not require permanent location access when occasional access suffices; location collection should be limited to what the feature needs — [DPO Consulting, "Geolocation and Mobile Apps: GDPR Requirements and Privacy Risks"](https://www.dpo-consulting.com/blog/geolocation-and-mobile-apps-gdpr-requirements-and-privacy-risks/)
- WIPO guide to data protection in mobile apps: data protection law applies based on where users are located or where processing takes place; covers lawful processing/legal grounds and transparent processing (privacy policies) for location data — [WIPO, "A guide to data protection in mobile applications"](https://www.wipo.int/documents/d/mobile-apps/docs-en-wipo-guide-data-protection-mobile-apps.pdf)
- EDPB issued guidance on the use of location data and contact-tracing tools, emphasizing pseudonymized identifiers and limiting broadcast data — [Inside Privacy, "EDPB Issues New Guidance on the Use of Location Data and Contact Tracing"](https://www.insideprivacy.com/covid-19/edpb-issues-new-guidance-on-the-use-of-location-data-and-contact-tracing-in-the-context-of-the-covid-19-outbreak/)

### Inferences
- For a location-sharing app, the lawful basis will almost always be consent (Art. 6(1)(a)) because continuous location tracking is not "necessary" for a core contract (Art. 6(1)(b)) and legitimate interests (Art. 6(1)(f)) is a hard fit for ongoing tracking of individuals' whereabouts; consent must be granular per purpose and revocable without blocking core functionality (Art. 7(4)).
- Because precise location can reveal sensitive aspects of life (health clinic visits, places of worship, relationships), location processing can incidentally process special-category data (Art. 9) — this is an inference, not a sourced statistic; treat location data as high-sensitivity by design.

### Gaps
- No primary EDBP location-data guideline text was fetched (only press coverage); exact EDPB position on ongoing location sharing (Guidelines 03/2021 on location data and contact tracing) was not verified at source.
- No statistics on how frequently location data processing is found to involve Art. 9 special-category data.

---

## Key Question 2: What GDPR user rights apply (access, rectification, erasure/right to be forgotten, data portability, objection)?

### Takeaway
Data subjects have GDPR rights to be informed, access (Art. 15), rectification (Art. 16), erasure/"right to be forgotten" (Art. 17), restriction (Art. 18), data portability (Art. 20), and objection (Art. 21); erasure and objection are not absolute and apply in defined circumstances; controllers must respond within one month (ICO guidance).

### Cited Findings
- Overview of individual rights: right to be informed, right of access, right to rectification, right to erasure, right to data portability, right to object — [ico.org.uk, "A guide to individual rights"](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/individual-rights/individual-rights/)
- Right to erasure (Art. 17): individuals may have personal data erased; also known as the "right to be forgotten"; not absolute, applies only in certain circumstances; requests may be verbal or written; controller must act within one month; relates only to data held at the time of the request — [ico.org.uk, "Right to erasure"](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/individual-rights/individual-rights/right-to-erasure/)
- GDPR rights articles: Art. 15 right of access; Art. 16 rectification; Art. 17 erasure; Art. 20 data portability (data obtained and reused across services; applies where processing is by automated means and based on consent or contract); Art. 21 right to object (includes an absolute right to opt out of direct marketing, Art. 21(2)) — article pages listed at [gdpr-info.eu, Chapter 3](https://gdpr-info.eu/chapter-3/); right-to-portability summary — [gdprcourse.co.uk, "Individual rights under GDPR"](https://gdprcourse.co.uk/blog/individual-rights-under-gdpr)
- Infringements of data subjects' rights (Arts. 12–22) are finable under Art. 83(5) (see Key Question 6) — [gdpr-info.eu, Art. 83 GDPR](https://gdpr-info.eu/art-83-gdpr/)

### Inferences
- A location-sharing app must provide users a way to export their location history (portability), delete it (erasure), correct inaccurate location records, and object to ongoing tracking; objection to direct marketing based on location profiling must be honored without exception.

### Gaps
- Exact ICO right-to-object page content was not fetched (403 on fetch); the absolute-direct-marketing point is taken from a secondary summary of Art. 21(2), which is well established but should be re-verified against gdpr-info.eu/art-21-gdpr/.
- No statistics on data-subject-request volumes for location data.

---

## Key Question 3: What is CCPA/CPRA and how does it differ from GDPR for consumer location data?

### Takeaway
The CCPA (as amended by the CPRA) is a California opt-out privacy law: it gives consumers rights to know, delete, correct, opt out of sale/sharing, and limit use of sensitive personal information, and it applies only to for-profit businesses meeting revenue or volume thresholds; unlike the GDPR it has no general opt-in consent requirement, no lawful-basis test, and no percentage-of-turnover fines, but it does provide a private right of action for certain data breaches.

### Cited Findings
- CCPA/CPRA definition of personal information includes geolocation (Cal. Civ. Code § 1798.140(v)(1)(G)); "precise geolocation" means data locating a consumer within a circle of radius 1,850 feet or less (§ 1798.140(w)); precise geolocation is sensitive personal information (§ 1798.140(ae)(1)(C)) — [CPPA, CCPA statute (current text)](https://cppa.ca.gov/pdf/20260101_ccpa_statute.pdf)
- Consumers have the right, at any time, to direct a business to limit use of their sensitive personal information (including precise geolocation) to what is necessary to perform the services or provide the goods reasonably expected (§ 1798.121(a)); right to correct inaccurate personal information (§ 1798.106(a)) — [CPPA, CCPA statute](https://cppa.ca.gov/pdf/20260101_ccpa_statute.pdf)
- CPPA FAQ: CCPA applies to for-profit businesses that collect consumers' personal information; consumer rights include the right to limit use/disclosure of sensitive personal information (L) and to correct inaccurate personal information (C); personal information examples include geolocation data; personal information does not include publicly available information — [CPPA FAQ](https://cppa.ca.gov/faq.html)
- Business applicability thresholds (secondary sources): annual gross revenue over $25 million; or buys/sells/shares personal information of 100,000+ consumers/households (CPRA raised from 50,000); or derives 50%+ of annual revenue from selling/sharing personal information — [Strike Graph](https://www.strikegraph.com/blog/getting-your-business-ready-for-the-california-privacy-rights-act-cpra-cpra); [JD Supra](https://www.jdsupra.com/legalnews/navigating-the-california-consumer-8837676/); [Data Protection Matters](https://www.data-protection-matters.com/laws/ccpa)
- CCPA/CPRA vs GDPR differences: GDPR requires a lawful basis and generally opt-in consent; CCPA/CPRA is opt-out (sale/sharing) with an additional right to limit sensitive PI; GDPR applies by territorial criteria regardless of company size; CCPA/CPRA applies only to threshold-meeting for-profit businesses; GDPR provides broad data-subject rights enforceable by supervisory authorities, CCPA/CPRA's private right of action is limited to certain data breaches — comparison drawn from sources above.

### Inferences
- A location-sharing app with California users likely processes "precise geolocation" as sensitive personal information and must honor "Limit the Use of My Sensitive Personal Information" requests; if the app sells or shares location-derived audiences for advertising, California consumers can opt out of that sale/sharing.
- GDPR compliance (consent, minimization, deletion) does not by itself satisfy CCPA/CPRA (e.g., opt-out of sale/sharing, sensitive-PI limitation, specific privacy policy disclosures) and vice versa.

### Gaps
- Exact current monetary thresholds (e.g., whether the $25M revenue figure is inflation-adjusted) were not verified against the statute text itself; threshold figures come from secondary summaries.
- No primary CPPA regulation text on the "sale/sharing" definition for location-based ad audiences was fetched.

---

## Key Question 4: What are data protection impact assessments (DPIAs) and when are they required for location processing?

### Takeaway
A DPIA is a pre-processing assessment of high-risk processing required by GDPR Art. 35; it is mandatory in defined cases (large-scale special-category data, systematic extensive profiling with legal effects, systematic monitoring of a publicly accessible area on a large scale), and continuous geolocation tracking of many users is flagged by the ICO as likely high risk, so a location-sharing app should expect to need one.

### Cited Findings
- Art. 35(1): where processing (particularly using new technologies) is likely to result in a high risk to rights and freedoms, the controller must carry out a DPIA prior to processing; Art. 35(3) lists cases where a DPIA is in particular required, including systematic monitoring of a publicly accessible area on a large scale (Art. 35(3)(c)); Art. 35(7) sets minimum DPIA contents (description of processing, necessity/proportionality, risk assessment, safeguards); Art. 35(11) requires review when risk changes — [gdpr-info.eu, Art. 35 GDPR](https://gdpr-info.eu/art-35-gdpr/)
- ICO: "tracking," including tracking an individual's geolocation or behaviour, is processing likely to result in high risk; a DPIA is required where such processing is combined with EDPB criteria (e.g., large scale); systematic monitoring of a publicly accessible area on a large scale automatically requires a DPIA — [ico.org.uk, "When do we need to do a DPIA?"](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/accountability-and-governance/data-protection-impact-assessments-dpias/when-do-we-need-to-do-a-dpia/)
- Irish DPC: DPIA is mandatory where processing is likely to result in a high risk, including large-scale processing and systematic tracking of location or behaviour — [dataprotection.ie, "Data Protection Impact Assessments"](https://www.dataprotection.ie/en/organisations/know-your-obligations/data-protection-impact-assessments)
- EDPB/WP29 nine DPIA criteria; "two-criteria rule" (two of nine criteria generally indicate high risk); large scale judged by number of people, volume/range of data, duration, geographic extent — [BDE, "When Is a DPIA Required?"](https://www.bdemerson.com/article/when-is-a-dpia-required)
- Prior consultation with a supervisory authority (Art. 36) is required where a DPIA indicates high risk that cannot be mitigated — article page at [gdpr-info.eu, Art. 36 GDPR](https://gdpr-info.eu/art-36-gdpr/)

### Inferences
- A location-sharing app that continuously tracks users' geolocation at scale likely triggers a mandatory DPIA under Art. 35(3)(c)-style analysis and/or the ICO's "geolocation tracking" high-risk indicator; the DPIA must be completed before processing begins and revisited when risk changes.

### Gaps
- No bright-line rule on what user count or tracking frequency makes location processing "large scale" or "systematic" — this is a case-by-case assessment; no specific statistics on DPIA enforcement for location apps.

---

## Key Question 5: What are the rules for international data transfers (adequacy decisions, Standard Contractual Clauses)?

### Takeaway
Under GDPR Chapter V (Arts. 44–49), personal data may be transferred outside the EEA only to countries with an adequacy decision (Art. 45), with appropriate safeguards such as Commission-approved Standard Contractual Clauses (Art. 46), Binding Corporate Rules (Art. 47), or under narrow derogations such as explicit consent (Art. 49); adequacy removes the need for further safeguards but decisions are subject to periodic review and withdrawal.

### Cited Findings
- European Commission: the Commission may determine a non-EU country offers an adequate level of protection under Art. 45 GDPR; effect is that data flows to that country without further safeguards, as if intra-EU; adequacy decisions can be maintained, amended, or withdrawn — [European Commission, "Data protection adequacy for non-EU countries"](https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en)
- Adequate countries/territories listed by the Commission: Andorra, Argentina, Brazil, Canada (commercial organisations), Faroe Islands, Guernsey, Israel, Isle of Man, Japan, Jersey, New Zealand, Republic of Korea, Switzerland, United Kingdom (GDPR and LED; renewed Dec 2025), United States (commercial organisations participating in the EU-US Data Privacy Framework; adequacy decision adopted 10 July 2023), Uruguay, and the European Patent Organisation — [European Commission adequacy page](https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en)
- Standard Contractual Clauses (SCCs): Commission-approved model clauses with four modules for different controller/processor/sub-processor roles; individuals can enforce rights against exporter and importer; relevant where no adequacy decision applies — [Irish DPC, "Transfers of Personal Data to Third Countries"](https://www.dataprotection.ie/en/organisations/international-transfers/transfers-personal-data-third-countries-or-international-organisations)
- Other Chapter V tools: Binding Corporate Rules (Art. 47), codes of conduct/certification, and derogations for specific situations including explicit consent and necessity for contract performance (Art. 49) — [gdpr-info.eu, Key Issues: Third Countries](https://gdpr-info.eu/issues/third-countries/)

### Inferences
- A location-sharing app hosting user location data on US servers can transfer lawfully if the recipient participates in the EU-US Data Privacy Framework (adequacy) or under SCCs; transfers to countries without adequacy or safeguards (Art. 44) are prohibited absent a derogation.

### Gaps
- Post-Schrems II transfer impact assessment (TIA) requirements for SCC transfers were not verified in this research; treat as a gap requiring confirmation against EDPB recommendations (02/2021) and the Irish DPC/Schrems II guidance.

---

## Key Question 6: What are the penalties for non-compliance with GDPR and CCPA?

### Takeaway
GDPR administrative fines reach up to €20 million or 4% of total worldwide annual turnover (whichever is higher) for infringements of processing principles (Arts. 5–7), data-subject rights (Arts. 12–22), and international transfer rules (Arts. 44–49); up to €10 million or 2% for other obligations; CCPA/CPRA penalties (2025 adjusted) are up to $2,663 per violation and $7,988 per intentional violation or violation involving minors under 16, plus statutory damages of $107–$799 per consumer per incident for certain breaches.

### Cited Findings
- GDPR fines (Art. 83): up to €10,000,000 or 2% of worldwide annual turnover for obligations under Arts. 8–11, 25–39, 42–43 (Art. 83(4)); up to €20,000,000 or 4% for principles incl. consent (Arts. 5–7), data-subject rights (Arts. 12–22), and transfers to third countries (Arts. 44–49) (Art. 83(5)); amount set case-by-case using factors in Art. 83(2) (nature/gravity/duration, intent, mitigation, previous infringements, cooperation, category of data, etc.) — [gdpr-info.eu, Art. 83 GDPR](https://gdpr-info.eu/art-83-gdpr/)
- CCPA/CPRA penalties 2025 (effective from CPPA announcement of 17 Dec 2024): monetary damages per consumer per incident not less than $107 and not greater than $799 or actual damages (Civil Code § 1798.150(a)(1)(A), previously $100–$750); administrative fines not more than $2,663 per violation or $7,988 for each intentional violation and violations involving consumers known to be under 16 (§ 1798.155(a); previously $2,500/$7,500) — [CPPA, "CCPA Fines and Penalties" announcement](https://cppa.ca.gov/announcements/2024/20241217.html)
- CCPA civil penalties context: up to $2,500 per violation and $7,500 per intentional violation under the statute (pre-adjustment figures) — [IAPP, CCPA enforcement infographic](https://www.iapp.org/resources/article/infographic-ccpa-enforcement); [Usercentrics, "CCPA penalties and fines"](https://usercentrics.com/knowledge-hub/ccpa-penalties/)

### Inferences
- GDPR exposure for a location-sharing app is dominated by Art. 83(5) (4% of turnover) because location processing touches the core principles, consent, user rights, and potentially cross-border transfers — the highest fine tier.
- CCPA/CPRA penalties are per-violation and can multiply quickly across many consumers, but lack GDPR's turnover-linked ceiling.

### Gaps
- No verified statistics on actual GDPR or CCPA fines imposed specifically for location-data violations; enforcement-tracker data (Osano) was found but not mined.

---

## Suggested sources for follow-up
- GDPR full text: EUR-Lex, Regulation (EU) 2016/679 — [eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32016R0679](http://eur-lex.europa.eu/legal-content/EN/TXT/?uri=uriserv%3AOJ.L_.2016.119.01.0001.01.ENG&toc=OJ%3AL%3A2016%3A119%3ATOC)
- EDPB consent guidelines 05/2020 and EDPB location-data guidance 03/2021: [edpb.europa.eu](https://edpb.europa.eu) (not directly fetched in this round)
- CNIL/ICO location-data and mobile-app guidance for practical retention/minimization periods (not fetched; marked as gap)
