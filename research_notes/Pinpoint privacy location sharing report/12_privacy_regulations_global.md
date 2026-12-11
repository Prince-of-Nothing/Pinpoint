# Privacy Regulations Global — Location Data and Location-Sharing Apps

## 1. Brazil LGPD (Lei Geral de Proteção de Dados) — key requirements for location data

### Takeaway
Brazil's LGPD (Law 13.709/2018) treats location data as personal data whenever it can be associated with an identified or identifiable individual, but does not expressly list location data in the statutory "sensitive personal data" category; processing sensitive data requires specific, highlighted consent and location data that reveals sensitive inferences (e.g., visits to health clinics or places of worship) may be treated as sensitive under a broad reading of Art. 11 §1.

### Cited Findings
- LGPD Art. 5(I) defines "personal data" as information regarding an identified or identifiable natural person. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- The Brazilian Ministry of Cities classifies "dados de localização, como por exemplo, a função de dados de localização no celular" (location data, such as mobile location data) as personal data. — [Source](https://www.gov.br/cidades/pt-br/acesso-a-informacao/lei-geral-de-protecao-de-dados-pessoais-2013-lgpd/classificacao-dos-dados-pessoais)
- LGPD Art. 5(II) defines "sensitive personal data" as data on racial/ethnic origin, religious belief, political opinion, union or religious/philosophical/political organization membership, health or sex life, genetic or biometric data — location data is NOT expressly listed. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- Brazilian law firm CM ADV: "Geolocation is not expressly listed as sensitive personal data in Article 5, item II, of the LGPD, but it has an extraordinary potential for inference" from repeated coordinates over time. — [Source](https://cassiusmarques.adv.br/en/geolocation-data-in-ride-hailing-apps/)
- CM ADV: "A LGPD não inclui dados de localização expressamente no rol de dados sensíveis do artigo 11" (LGPD does not include location data expressly in the Art. 11 sensitive list). — [Source](https://cassiusmarques.adv.br/dados-localizacao-privacidade-usos-legitimos/)
- LGPD Art. 11: processing of sensitive personal data may occur only with the data subject's specific and highlighted consent for specific purposes, or in enumerated exceptions (legal obligation, protection of life, health by professionals, fraud prevention in registration/authentication, etc.). — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 11 §1: the sensitive-data rules apply to any processing of personal data that reveals sensitive data and may cause harm to the data subject. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 7: personal data may be processed only on legal bases including consent (Art. 7(I)), contract performance (Art. 7(V)), legitimate interests (Art. 7(IX)), protection of life (Art. 7(VII)), etc. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 8: consent must be given in writing or by another means demonstrating the data subject's will; refers to determined purposes, generic authorizations are null; consent is revocable at any time via free and facilitated procedure; controller bears burden of proving valid consent. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 6: processing must observe principles including purpose, adequacy, necessity, free access, data quality, transparency, security, prevention, non-discrimination, and accountability. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 46: controllers/processors must adopt technical and administrative security measures from product/service conception through execution. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 38: ANPD may require a data protection impact assessment, including for sensitive data operations. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- LGPD Art. 9: when consent is required, the data subject must be given clear, adequate, and ostensible information on purpose, form/duration of processing, controller identity/contact, shared use, responsibilities, and rights (Art. 18 rights). Misleading/abusive information nullifies consent. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- ANPD FAQ confirms LGPD uses an open concept of personal data; behavioral profiling data may be personal data if the person is identified (Art. 12 §2). — [Source](https://www.gov.br/anpd/pt-br/acesso-a-informacao/perguntas-frequentes)

### Inferences
- For a location-sharing app in Brazil, ongoing collection of precise location is personal data; a lawful basis (most likely consent, or legitimate interests with a data protection impact assessment) is required before collection.
- Because location can reveal health, religion, or other sensitive attributes (Art. 11 §1), a location-sharing app should treat precise location as effectively sensitive and obtain specific, highlighted consent rather than relying on a broad terms-of-service acceptance.
- Consent must be purpose-specific and revocable, so the app must offer an easy, free way for users to withdraw location-sharing consent.

### Gaps
- No ANPD binding regulation or court decision squarely holding that standalone precise geolocation data is "sensitive personal data" under Art. 5(II) was found; this remains an interpretive/inferential question.
- LGPD does not define a numeric precision threshold for "location data" (unlike US state laws' 1,750/1,850 ft radii).

---

## 2. Canada PIPEDA — principles for personal information including location

### Takeaway
PIPEDA applies the 10 fair information principles to personal information; Canada's OPC treats granular/ongoing location data as highly sensitive personal information, requires meaningful consent (users must understand nature, purpose, and consequences), and requires an appropriate, reasonable, and legitimate purpose — continual background location collection for advertising was found inappropriate and disproportionate in the Tim Hortons investigation.

### Cited Findings
- PIPEDA's 10 fair information principles (Schedule 1): accountability, identifying purposes, consent, limiting collection, limiting use/disclosure/retention, accuracy, safeguards, openness, individual access, challenging compliance. — [Source](https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda%5Fbrief/)
- PIPEDA Principle 4.3 (Schedule 1): knowledge and consent of the individual are required for collection, use, or disclosure of personal information, except where inappropriate. — [Source](https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda%5Fbrief/)
- PIPEDA s. 6.1: for consent to be valid, it must be reasonable to expect that the individual understands the nature, purpose, and consequences of the collection, use, or disclosure. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- PIPEDA s. 5(3): an organization may collect, use, or disclose personal information only for purposes that a reasonable person would consider appropriate in the circumstances. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- OPC Tim Hortons investigation (2022): the app collected granular GPS location as often as every few minutes, including when the app was closed (2,700+ times in <5 months), to infer home/work and competitor visits. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- OPC Tim Hortons finding: large volumes of granular location data "can be highly sensitive personal information" because movements can reveal medical conditions, religious beliefs, sexual preferences, social/political affiliations. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- OPC Tim Hortons finding: continual background collection of granular location for targeted advertising was NOT an appropriate/legitimate purpose; loss of privacy not proportional to benefits. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- OPC Tim Hortons finding: Tim Hortons did not obtain valid consent — it failed to inform users collection continued when the app was closed, made misleading statements (said collection only when app open), and failed to communicate consequences of consenting. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)
- OPC mobile app guidance: avoid collecting movement/location data unless it relates directly to the app and you have the user's informed consent. — [Source](https://www.priv.gc.ca/en/privacy-topics/technology/mobile-and-digital-devices/mobile-apps/gd_app_201210)
- BLG summary of the Tim Hortons decision: Canadian regulators consider granular location data sensitive because it can determine where an individual lives and works and can indicate religion, medical treatment, etc. — [Source](https://www.blg.com/en/insights/2022/06/key-takeaways-for-businesses-when-using-location-tracking-technologies)

### Inferences
- Under PIPEDA, a location-sharing app must obtain meaningful, informed consent before collecting granular location, disclose background collection clearly and up front, limit collection to what is necessary for the app's purpose, and not use location for unrelated purposes (e.g., advertising) without a fresh appropriate purpose and consent.
- Consent obtained via misleading iOS/Android permission language is invalid under PIPEDA.

### Gaps
- PIPEDA itself does not contain a standalone numeric fine schedule for substantive privacy violations; monetary penalties under PIPEDA are offence-based (e.g., breach-notification failures) rather than general civil penalties — see enforcement section below.
- PIPEDA applies to federally regulated organizations and interprovincial data; provincially regulated organizations in BC, Alberta, and Quebec are covered by substantially similar provincial statutes (PIPA-BC, PIPA-AB, Quebec Private Sector Act).

---

## 3. US state privacy laws — Virginia VCDPA, Colorado CPA, Connecticut CTDPA, Utah UCPA — location data provisions

### Takeaway
Virginia, Connecticut, and Utah treat precise geolocation data as "sensitive data" requiring heightened protection; Colorado originally did not but added it by statute in May 2025 (SB 25-276). Virginia, Colorado, and Connecticut use an opt-in consent model for sensitive data; Utah uses notice + opt-out. All four define precise geolocation by a radius (1,750 ft in VA/CT; 1,850 ft in CO/CA-style; Utah uses "specific geolocation data").

### Cited Findings
- CTDPA (Conn. Gen. Stat. § 42-515(27)): "Precise geolocation data" = information derived from technology including GPS-level latitude/longitude that identifies the specific location of an individual within a radius of 1,750 feet; excludes content of communications and utility metering data. — [Source](https://www.cga.ct.gov/current/pub/chap_743jj.htm)
- CTDPA (§ 42-515(38)): "Sensitive data" includes precise geolocation data, plus racial/ethnic origin, religious beliefs, health condition/diagnosis, sex life, sexual orientation, citizenship/immigration status, genetic/biometric data for unique identification, data from a known child, consumer health data, crime-victim status. — [Source](https://www.cga.ct.gov/current/pub/chap_743jj.htm)
- CTDPA § 42-520(a)(4): a controller shall not process sensitive data concerning a consumer without obtaining the consumer's consent (COPPA for known children). — [Source](https://www.cga.ct.gov/current/pub/chap_743jj.htm)
- CTDPA § 42-529a(2)-(3): a controller offering online services to minors may not collect a minor's precise geolocation unless reasonably necessary and a signal indicates collection to the minor; requires the minor's consent (or parent's if under 13). — [Source](https://www.cga.ct.gov/current/pub/chap_743jj.htm)
- VCDPA defines "precise geolocation data" as sensitive data (Scholarly comparison: Va. Code § 59.1-575). — [Source](https://doi.org/10.58112/jil.45-4.4)
- VCDPA: sensitive data (including precise geolocation data) may not be processed without the consumer's consent — an opt-in/privacy-by-default position. — [Source](https://doi.org/10.58112/jil.45-4.4)
- Colorado CPA (C.R.S. § 6-1-1303(17.4)): "Precise geolocation data" = information identifying present/past location of a device linkable to an individual within a radius of 1,850 feet (GPS or any device-derived data); excludes communications content and utility metering. — [Source](https://law.justia.com/codes/colorado/title-6/fair-trade-and-restraint-of-trade/article-1/part-13/section-6-1-1303/)
- Colorado CPA (C.R.S. § 6-1-1303(24)): original "sensitive data" definition did NOT include precise geolocation; covered racial/ethnic origin, religious beliefs, health condition, sex life/sexual orientation, citizenship status, genetic/biometric data, data from a known child, biological data. — [Source](https://law.justia.com/codes/colorado/title-6/fair-trade-and-restraint-of-trade/article-1/part-13/section-6-1-1303/)
- Colorado SB 25-276 (signed May 23, 2025) amended the CPA to ADD precise geolocation data as a category of sensitive data and clarified the duty to obtain consent before processing or selling sensitive data. — [Source](https://coag.gov/app/uploads/2025/07/CPA2025NoticeandSBP.pdf)
- Colorado CPA § 6-1-1308(7): a controller shall not process a consumer's sensitive data without first obtaining the consumer's consent (or parent/guardian consent for a known child). — [Source](https://leg.colorado.gov/laws/session-laws/890/download)
- Colorado CPA Rules Rule 6.10: controllers must obtain consent to process sensitive data, including sensitive data inferences (e.g., precise geolocation used to infer a visit to a mosque or reproductive-health clinic). — [Source](https://coag.gov/app/uploads/2023/03/FINAL-CLEAN-2023.03.15-Official-CPA-Rules.pdf)
- Utah UCPA: "specific geolocation data" is sensitive data; but Utah does NOT use an opt-in default — it requires clear notice and an opportunity to opt out of processing (the biggest difference from VA/CO/CT). — [Source](https://doi.org/10.58112/jil.45-4.4)
- Wiley US State Privacy Law Guide confirms: VCDPA, CTDPA, and UCPA each list precise/specific geolocation data within sensitive data; CPA (pre-amendment) did not. — [Source](https://www.wiley.law/assets/htmldocuments/2023%20US%20State%20Privacy%20Law%20Guide.pdf)
- SafeGuard whitepaper: Virginia and Connecticut require opt-in consent for collection and processing of precise geolocation data; definitions vary slightly between states. — [Source](https://safeguardprivacy.com/wp-content/uploads/2024/08/Sensitive-Data-Whitepaper-August-2024-SafeGuard-Privacy.pdf)
- CIPL comparison: precise geolocation data is recognized as sensitive by most US state laws; Colorado was an exception until its 2025 amendment; Maryland is also noted as not mentioning it. — [Source](https://info.hunton.com/hubfs/CIPL/CIPL_Comparison_US_State_Privacy_Laws_Nov25.pdf)
- UCPA applicability: for-profit entities doing business in/targeting Utah with $25M+ annual revenue and processing data of 100,000+ Utah consumers or 25,000+ consumers with >50% revenue from sale of personal data. — [Source](https://www.foley.com/wp-content/uploads/2026/01/U.S.-State-Comprehensive-Consumer-Privacy-Law-Comparison-Chart_V16.pdf)
- VCDPA applicability: for-profit entities doing business in/targeting Virginia, controlling/processing personal data of 100,000+ consumers or 25,000+ consumers with >50% revenue from sale of personal data. — [Source](https://www.foley.com/wp-content/uploads/2026/01/U.S.-State-Comprehensive-Consumer-Privacy-Law-Comparison-Chart_V16.pdf)
- CTDPA applicability: for-profit entities in/targeting Connecticut processing 100,000+ consumers (excluding payment-transaction-only data) or 25,000+ consumers with >25% revenue from sale of personal data. — [Source](https://www.foley.com/wp-content/uploads/2026/01/U.S.-State-Comprehensive-Consumer-Privacy-Law-Comparison-Chart_V16.pdf)
- CPA applicability: entities doing business in/targeting Colorado controlling/processing personal data of 100,000+ Colorado residents or 25,000+ residents with revenue/discount from sale of personal data. — [Source](https://www.foley.com/wp-content/uploads/2026/01/U.S.-State-Comprehensive-Consumer-Privacy-Law-Comparison-Chart_V16.pdf)

### Inferences
- A location-sharing app that collects precise geolocation (GPS-level) from users in Virginia, Connecticut, or Colorado (post-May 2025) must obtain opt-in consent before processing it as sensitive data.
- In Utah, the same precise geolocation is sensitive but the app may rely on notice + opt-out rather than prior opt-in consent.
- Minors' precise geolocation receives special treatment in Connecticut (consent + collection signal + necessity limits).
- Thresholds matter: a small location-sharing app below the consumer-count/revenue thresholds may not be covered by these state laws at all.

### Gaps
- Exact numeric threshold for Utah's "specific geolocation data" radius was not separately located in the sources reviewed (Wiley groups it with VA/CT but the statute text was not fetched).
- Whether Colorado's 2025 amendment applies with retroactive effect to previously collected location data was not addressed in the sources reviewed.

---

## 4. Opt-in (GDPR-style) vs opt-out (CCPA-style) consent models — key differences

### Takeaway
Opt-in (GDPR/LGPD and VA/CT/CO sensitive-data model) prohibits processing of sensitive location data by default and requires affirmative consent first; opt-out (CCPA/CPRA and Utah sensitive-data model) allows processing by default but requires the business to honor a consumer's election to limit or opt out. The practical difference is who bears the burden of acting and whether processing can begin before any user choice.

### Cited Findings
- GDPR-style/opt-in logic: LGPD Art. 11 requires specific, highlighted consent before processing sensitive data; Art. 8 §4 voids generic/blanket authorizations; consent is revocable at any time. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- Scholarly comparison (JIL): the VaCDPA "bars controllers from processing sensitive data unless and until they acquire the consumer's consent" — an opt-in/privacy-by-default position; "Comparably, the CCPA merely requires businesses who collect sensitive personal information to inform consumers about these practices and to provide them with the opportunity to limit—through an opt-out mechanism—some future processing." — [Source](https://doi.org/10.58112/jil.45-4.4)
- UCPA (Utah) "merely requiring controllers and processors to provide the consumer with a 'clear notice and an opportunity to opt out of the processing'" for sensitive data — opt-out, not opt-in. — [Source](https://doi.org/10.58112/jil.45-4.4)
- CPRA/CCPA Cal. Civ. Code § 1798.121(a): consumer has the right "at any time" to direct a business to limit use/disclosure of sensitive personal information to what is necessary to perform services reasonably expected. — [Source](https://leginfo.legislature.ca.gov/faces/codes_displaySection.xhtml?lawCode=CIV&sectionNum=1798.121)
- CPRA/CCPA § 1798.135(a): businesses selling/sharing personal info or using sensitive PI beyond authorized purposes must provide "Do Not Sell or Share My Personal Information" and "Limit the Use of My Sensitive Personal Information" links (opt-out mechanisms). — [Source](https://leginfo.legislature.ca.gov/faces/codes_displayText.xhtml?division=3.&lawCode=CIV&part=4.&title=1.81.5)
- Colorado CPA Rules Rule 7.03: valid consent must be a clear affirmative action, freely given, specific, informed, and unambiguous; pre-ticked boxes, silence/inactivity, broad TOS acceptance, and dark patterns are NOT valid consent. — [Source](https://coag.gov/app/uploads/2023/03/FINAL-CLEAN-2023.03.15-Official-CPA-Rules.pdf)
- LGPD Art. 8 §5: consent is revocable at any time via a free and facilitated procedure. — [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)

### Inferences
- Under an opt-in model, a location-sharing app may not collect/use precise location for sensitive purposes until the user affirmatively opts in; under opt-out, it may begin collection and only must stop/limit upon user request.
- "Right to limit" (CPRA) is narrower than full opt-out of sale/sharing: it limits use to what is necessary for expected services plus enumerated exceptions (security, safety, short-term transient use, etc.).
- Opt-in regimes impose higher up-front design burdens (consent UI before any location access), while opt-out regimes impose ongoing honoring-of-signals burdens (Do Not Sell/Share links, opt-out preference signals).

### Gaps
- No direct side-by-side statutory comparison of the GDPR itself was sourced in this note set (GDPR is referenced as the opt-in archetype but its text was not fetched); the focus was LGPD/PIPEDA/US states per the assignment.

---

## 5. Enforcement mechanisms and penalties in each jurisdiction

### Takeaway
Brazil (ANPD) fines up to 2% of Brazilian revenue capped at R$ 50M per infraction plus corrective/data suspensions; Canada (OPC) investigates and issues findings but cannot directly fine under PIPEDA (offence-based fines up to CAD 100,000 exist for breach-notification/obstruction offences; enforcement via Federal Court); US states enforce via the Attorney General with civil penalties per violation (CA $2,500/$7,500; VA/UT $7,500; CO up to $20,000 per violation / $500,000 per series; CT $5,000 per willful violation), cure periods ranging from 30 days to expired, and no private right of action under any of the four state laws.

### Cited Findings — Brazil (LGPD)
- LGPD Art. 52: administrative sanctions by ANPD include warning, simple fine up to 2% of the private legal entity's revenue in Brazil in its last fiscal year (excluding taxes), capped at R$ 50,000,000 (50 million reais) per infraction; daily fine; publicizing the infraction; blocking personal data; deleting personal data; partial database suspension (max 6 months); suspension of processing activity (max 6 months); partial/total prohibition of data-processing activities. — [Source](https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm)
- LGPD Art. 52 §1: sanctions applied after an administrative procedure with full defense, gradually/isolated/cumulative, considering gravity/nature, good faith, advantage gained, economic condition, recidivism, damage, cooperation, internal mechanisms, governance policies, corrective measures, proportionality. — [Source](https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm)
- ANPD Resolution CD/ANPD No. 4 (24 Feb 2023) establishes the dosimetria (fine-calculation) methodology: base value multiplied by aggravating/mitigating circumstances, bounded by minimums and the 2%/R$50M cap. — [Source](https://www.gov.br/anpd/pt-br/assuntos/noticias/anpd-publica-regulamento-de-dosimetria/Resolucao...)
- LGPD Art. 52 §2: LGPD sanctions do not replace administrative, civil, or criminal sanctions under other specific legislation (e.g., Consumer Defense Code Law 8.078/90). — [Source](https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm)

### Cited Findings — Canada (PIPEDA)
- PIPEDA enforcement: the Privacy Commissioner investigates complaints and issues findings/reports; the Commissioner cannot directly order compliance, levy penalties, or award damages under PIPEDA; a complainant may apply to the Federal Court. — [Source](https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda-complaints-and-enforcement-process/enforcement-of-pipeda/)
- PIPEDA offence-based penalties: failure to report breaches, failure to maintain breach records, obstruction — referral for criminal prosecution; conviction fines up to CAD 100,000 per violation (summary conviction up to $10,000; indictment up to $100,000). — [Source](https://presencis.com/regulations/pipeda/penalties)
- PIPEDA penalties summary: offence, summary conviction fine up to $10,000; offence, indictment fine up to $100,000. — [Source](https://imisofts.com/blog/pipeda)
- The Tim Hortons matter was "well-founded and conditionally resolved" via voluntary commitments (delete data, privacy management program) rather than a monetary penalty. — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)

### Cited Findings — United States (state laws)
- CCPA/CPRA (Cal. Civ. Code § 1798.155, § 1798.199.90): administrative fine up to $2,500 per violation or $7,500 for each intentional violation or each violation involving minors' personal information, enforced by the California Privacy Protection Agency (CPPA); civil actions by the Attorney General with same penalties; no general private right of action (limited to certain data-breach circumstances under § 1798.150). — [Source](https://leginfo.legislature.ca.gov/faces/codes_displayText.xhtml?division=3.&lawCode=CIV&part=4.&title=1.81.5)
- Virginia VCDPA: enforced by the Virginia Attorney General; 30-day cure period; civil penalties up to $7,500 per violation; no private right of action. — [Source](https://www.oag.state.va.us/consumer-protection/files/tips-and-info/Virginia-Consumer-Data-Protection-Act-Summary-2-2-23.pdf)
- Utah UCPA: enforced exclusively by the Utah Attorney General; permanent 30-day cure period; civil penalties up to $7,500 per uncured violation; no private right of action. — [Source](https://le.utah.gov/xcode/Title13/Chapter61/13-61-S402.html)
- Colorado CPA (§ 6-1-1311): Attorney General and District Attorneys have exclusive enforcement authority; no private right of action; violations are deceptive trade practices; penalties up to $20,000 per violation where each consumer is a separate violation, max $500,000 for any related series of violations (per Colorado consumer protection law § 6-1-112); 60-day cure notice required pre-enforcement until Jan. 1, 2025 (then repealed). — [Source](https://leg.colorado.gov/laws/session-laws/890/download) and [Source](https://www.orrick.com/en/Insights/2021/07/Colorado-Enacts-Comprehensive-Privacy-Legislation)
- Connecticut CTDPA: enforced by the Attorney General under the Connecticut Unfair Trade Practices Act (CUTPA); civil penalties up to $5,000 per willful violation; first monetary penalty was an $85,000 settlement. — [Source](https://portal.ct.gov/ag/sections/privacy/the-connecticut-data-privacy-act)

### Inferences
- Enforcement is overwhelmingly regulator-led (agency/attorney general) rather than private-litigation-led in all jurisdictions covered; private rights of action are absent under VCDPA, CPA, CTDPA, UCPA, and limited under CPRA.
- Per-violation penalties can aggregate quickly for an app with many users (each affected user may count as a separate violation), making location-data non-compliance potentially expensive at scale.
- Cure periods (30 days in VA/UT/CT; 60 days previously in CO; now lapsed) give businesses a window to fix before penalties accrue.

### Gaps
- No actual monetary penalty amounts were found specifically for location-data violations under VCDPA/CPA/CTDPA/UCPA; the only concrete state monetary example located was Connecticut's $85,000 settlement for deficient privacy policies (not location-specific).
- PIPEDA fine figures relate to offence-based provisions (breach notification/obstruction), not general privacy-principle violations; general PIPEDA contraventions carry no direct fine.

---

## 6. How these regulations define "sensitive" or "precise" location data

### Takeaway
"Precise geolocation/specific geolocation" is defined by a radius threshold: 1,750 feet (Virginia, Connecticut), 1,850 feet (Colorado, California), and an unstated radius (Utah "specific geolocation data"). Whether location data is "sensitive" differs: VA, CT, CO (post-May-2025), and UT list precise/specific geolocation as sensitive; Brazil's LGPD does not list it as sensitive but treats it as personal data and as potentially sensitive via inference (Art. 11 §1); Canada's PIPEDA treats granular/ongoing location as sensitive based on context and inference potential (OPC Tim Hortons finding).

### Cited Findings
- Cal. Civ. Code § 1798.140(w): "Precise geolocation" = data derived from a device used/intended to locate a consumer within a circle of radius 1,850 feet (except as prescribed by regulations). — [Source](https://leginfo.legislature.ca.gov/faces/codes%5FdisplaySection.xhtml?lawCode=CIV&sectionNum=1798.140)
- Cal. Civ. Code § 1798.140(bbb): "Sensitive personal information" includes a consumer's precise geolocation. — [Source](https://www.cppa.ca.gov/regulations/pdf/ccpa_statute_eff_20260101.pdf)
- CPA § 6-1-1303(17.4): precise geolocation data radius = 1,850 feet (GPS coordinates or any device-derived data locating within 1,850 ft). — [Source](https://law.justia.com/codes/colorado/title-6/fair-trade-and-restraint-of-trade/article-1/part-13/section-6-1-1303/)
- CTDPA § 42-515(27): precise geolocation data radius = 1,750 feet. — [Source](https://www.cga.ct.gov/current/pub/chap_743jj.htm)
- Utah UCPA: "specific geolocation data" is sensitive data (radius not separately confirmed in sources reviewed). — [Source](https://doi.org/10.58112/jil.45-4.4)
- VCDPA: precise geolocation data listed as sensitive data (Va. Code § 59.1-575). — [Source](https://doi.org/10.58112/jil.45-4.4)
- LGPD: location data is personal data (Ministry of Cities classification) but not in the Art. 5(II)/Art. 11 sensitive list; CM ADV notes inference potential and Art. 11 §1 reach. — [Source](https://www.gov.br/cidades/pt-br/acesso-a-informacao/lei-geral-de-protecao-de-dados-pessoais-2013-lgpd/classificacao-dos-dados-pessoais) and [Source](https://cassiusmarques.adv.br/en/geolocation-data-in-ride-hailing-apps/) and [Source](https://portaldalegislacao.presidencia.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)
- PIPEDA/OPC: granular location data "can be highly sensitive personal information" because it can infer home/work, medical conditions, religion, sexual preferences, affiliations; appropriateness/proportionality assessed under s. 5(3). — [Source](https://www.priv.gc.ca/en/opc-actions-and-decisions/investigations/investigations-into-businesses/2022/pipeda-2022-001?wbdisable=true)

### Inferences
- Radius thresholds (1,750 vs 1,850 ft) are essentially equivalent for practical purposes (city-block-level precision) and both capture typical GPS-level app location.
- A location-sharing app collecting continuous GPS data should assume it is handling "precise geolocation" in all US states with such definitions and treat it as sensitive in VA/CT/CO/UT/CA.
- Brazil and Canada lack a bright-line radius; sensitivity is determined contextually/inferentially, so documentation of why collection is necessary and proportionate is the safest compliance posture.

### Gaps
- Utah's exact numeric radius for "specific geolocation data" was not confirmed from the statute text in this research round.
- No jurisdiction defines "imprecise/coarse" location with a numeric threshold above which data falls out of scope; the boundary between precise and non-precise (e.g., ZIP-code-level) is left to interpretation.

---

**Research status:** All key questions addressed with primary or high-quality secondary sources; each fact carries an inline source URL. Remaining gaps are listed per section above; no statistics were fabricated.