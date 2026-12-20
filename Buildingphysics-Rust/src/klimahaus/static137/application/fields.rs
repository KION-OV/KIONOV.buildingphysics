use super::*;
// Only form fields meant to be transferred. Signature, declarations, split
// payment and the application date are deliberately outside this allowlist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Project,
    Technician,
    Contact,
    Private,
    Company,
    Public,
    Address,
    Schedule,
}
impl Group {
    pub fn active(self, contact: bool, recipient: Option<Recipient>) -> bool {
        match self {
            Self::Contact => contact,
            Self::Private => recipient == Some(Recipient::Private),
            Self::Company => matches!(recipient, Some(Recipient::Company | Recipient::Public)),
            Self::Public => recipient == Some(Recipient::Public),
            Self::Address => recipient.is_some(),
            _ => true,
        }
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Project => l.t("Gebäude", "Edificio"),
            Self::Technician => l.t("Antragstellender Techniker", "Tecnico richiedente"),
            Self::Contact => l.t("Abweichende Kontaktperson", "Referente diverso"),
            Self::Private => l.t("Privatperson", "Persona fisica"),
            Self::Company => l.t("Juristische Person", "Persona giuridica"),
            Self::Public => l.t("Öffentliche Verwaltung", "Amministrazione pubblica"),
            Self::Address => l.t("Rechnungsanschrift", "Indirizzo di fatturazione"),
            Self::Schedule => l.t("Bauzeit und Hinweise", "Lavori e note"),
        }
    }
    pub fn list(self) -> impl Iterator<Item = Field> {
        Field::ALL
            .iter()
            .copied()
            .filter(move |f| f.group() == self)
    }
}
macro_rules! fields{
 ($($f:ident,$g:ident,$xref:literal,$de:literal,$it:literal;)*)=>{
 #[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash,Serialize,Deserialize)]
 #[serde(rename_all="snake_case")]
 pub enum Field{$($f,)*}
 impl Field{
 pub const ALL:&'static[Self]=&[$(Self::$f,)*];
 pub fn group(self)->Group{match self{$(Self::$f=>Group::$g,)*}}
 pub fn label(self,l:Lang)->&'static str{match self{$(Self::$f=>l.t($de,$it),)*}}
 pub(super) fn xref(self)->u32{match self{$(Self::$f=>$xref,)*}}
 }
 }
}
fields! {
 Title,Project,1060,"Bezeichnung","Denominazione";
 Town,Project,1062,"Gemeinde","Comune";
 Zip,Project,1061,"Postleitzahl","CAP";
 Street,Project,1063,"Straße","Via";
 House,Project,1064,"Hausnummer","Numero civico";
 Parcel,Project,1065,"Bauparzelle","Particella edificiale";
 Cadastre,Project,1066,"Katastralgemeinde","Comune catastale";
 Technician,Technician,1055,"Vor- und Nachname","Nome e cognome";
 Phone,Technician,1056,"Telefon","Telefono";
 Pec,Technician,1057,"PEC","PEC";
 Email,Technician,1058,"E-Mail","E-mail";
 Tax,Technician,1059,"Steuernummer","Codice fiscale";
 Contact,Contact,1071,"Vor- und Nachname","Nome e cognome";
 ContactPhone,Contact,1072,"Telefon","Telefono";
 ContactPec,Contact,1073,"PEC","PEC";
 ContactEmail,Contact,1074,"E-Mail","E-mail";
 ContactTax,Contact,1075,"Steuernummer","Codice fiscale";
 Start,Schedule,103,"Baubeginn","Inizio lavori";
 Finish,Schedule,107,"Bauende","Fine lavori";
 Note,Schedule,101,"Bemerkungen","Note";
 First,Private,102,"Vorname","Nome";
 Last,Private,108,"Nachname","Cognome";
 PrivateTax,Private,100,"Steuernummer","Codice fiscale";
 PrivateEmail,Private,104,"E-Mail","E-mail";
 Company,Company,106,"Bezeichnung","Denominazione";
 Vat,Company,119,"MwSt.-Nr.","Partita IVA";
 CompanyTax,Company,122,"Steuernummer","Codice fiscale";
 CompanyEmail,Company,116,"E-Mail","E-mail";
 CompanyPec,Company,123,"PEC","PEC";
 Destination,Company,113,"Empfängerkodex","Codice destinatario";
 Office,Public,125,"Ämterkodex","Codice ufficio";
 Cup,Public,127,"CUP","CUP";
 Cig,Public,112,"CIG","CIG";
 InvoiceZip,Address,124,"Postleitzahl","CAP";
 InvoiceTown,Address,120,"Gemeinde","Comune";
 InvoiceStreet,Address,110,"Straße","Via";
 InvoiceHouse,Address,111,"Hausnummer","Numero civico";
}
impl Field {
    pub fn general(self) -> Option<&'static str> {
        Some(match self {
            Self::Title => "E13",
            Self::Town => "E15",
            Self::Parcel => "E18",
            Self::Technician => "E19",
            _ => return None,
        })
    }
    pub fn is_date(self) -> bool {
        matches!(self, Self::Start | Self::Finish)
    }
    pub fn email(self) -> bool {
        matches!(
            self,
            Self::Email
                | Self::Pec
                | Self::ContactEmail
                | Self::ContactPec
                | Self::PrivateEmail
                | Self::CompanyEmail
                | Self::CompanyPec
        )
    }
    pub fn optional(self, code: Option<Code>) -> bool {
        match self {
            Self::Note | Self::Cup | Self::Cig | Self::Destination => true,
            Self::Start | Self::Finish => {
                matches!(code, Some(Code::B1 | Code::B2 | Code::B3 | Code::B4))
            }
            _ => false,
        }
    }
}
