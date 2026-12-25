// Civis-NL CBS StatLine ingestion config.
// Each entry downloads one (table × filter) slice and maps its columns to tidy series names.
// Dimension keys are resolved by Title at fetch time (CBS pads keys with spaces; never hard-code them).

export const PROVINCES = [
  ["NL01", "Netherlands"],
  ["PV20", "Groningen"],
  ["PV21", "Friesland"],
  ["PV22", "Drenthe"],
  ["PV24", "Flevoland"],
  ["PV23", "Overijssel"],
  ["PV25", "Gelderland"],
  ["PV26", "Utrecht"],
  ["PV27", "Noord-Holland"],
  ["PV28", "Zuid-Holland"],
  ["PV29", "Zeeland"],
  ["PV30", "Noord-Brabant"],
  ["PV31", "Limburg"],
];

// National economic series (monthly / quarterly / annual). Output: econ_monthly.csv
export const ECON = [
  {
    table: "70936ned",
    name: "cpi",
    columns: { JaarmutatieCPI_1: "cpi_yoy" },
  },
  {
    table: "83693NED",
    name: "consumer_confidence",
    columns: {
      Consumentenvertrouwen_1: "consumer_confidence",
      EconomischKlimaat_2: "economic_climate",
      Koopbereidheid_3: "buying_willingness",
      EconomischeSituatieLaatste12Maanden_4: "econ_situation_last12m",
      EconomischeSituatieKomende12Maanden_5: "econ_situation_next12m",
      FinancieleSituatieLaatste12Maanden_6: "fin_situation_last12m",
      FinancieleSituatieKomende12Maanden_7: "fin_situation_next12m",
      GunstigeTijdVoorGroteAankopen_8: "good_time_big_purchases",
    },
  },
  {
    table: "81234ned",
    name: "producer_confidence",
    dims: {
      BedrijfstakkenBranchesSBI2008: "C Industrie",
      Marges: "Waarde",
      Seizoencorrectie: "Seizoengecorrigeerde cijfers",
    },
    columns: {
      Producentenvertrouwen_1: "producer_confidence",
      VerwachteBedrijvigheid_2: "producer_expected_activity",
      OordeelOrderpositie_3: "producer_order_position",
      OordeelVoorraden_4: "producer_stocks",
    },
  },
  {
    table: "82242NED",
    name: "bankruptcies",
    slices: [
      { dims: { TypeGefailleerde: "Totaal rechtsvormen Nederland/buitenland" }, prefix: "" },
      { dims: { TypeGefailleerde: "Bedrijven en instellingen" }, prefix: "companies_" },
    ],
    columns: { UitgesprokenFaillissementen_1: "bankruptcies" },
  },
  {
    table: "80590ned",
    name: "labour",
    dims: { Geslacht: "Totaal", Leeftijd: "15 tot 75 jaar" },
    columns: {
      NietSeizoengecorrigeerd_1: "labour_force_k",
      NietSeizoengecorrigeerd_3: "employed_k",
      NietSeizoengecorrigeerd_5: "unemployed_k",
      NietSeizoengecorrigeerd_7: "unemployment_rate",
      NietSeizoengecorrigeerd_11: "participation_gross_pct",
      NietSeizoengecorrigeerd_13: "participation_net_pct",
    },
  },
  {
    table: "85663NED",
    name: "wages",
    dims: {
      CaoSectoren: "Totaal cao-sectoren",
      BedrijfstakkenBranchesSBI2008: "A-U Alle economische activiteiten",
      Versie: "Huidige cijfers",
    },
    columns: {
      CaoLonenPerMaandExclBijzBeloningen_1: "cao_wage_index",
      ContractueleLoonkostenPerMaand_5: "cao_wage_cost_index",
      CaoLonenPerMaandExclBijzBeloningen_8: "cao_wage_yoy",
    },
  },
  {
    table: "85773NED",
    name: "house_prices",
    columns: {
      PrijsindexVerkoopprijzen_1: "house_price_index",
      OntwikkelingTOVEenJaarEerder_3: "house_price_yoy",
      GemiddeldeVerkoopprijs_7: "house_avg_sale_price",
      VerkochteWoningen_4: "house_sales",
    },
  },
  {
    table: "85592NED",
    name: "energy_prices",
    dims: { Btw: "Inclusief btw" },
    columns: {
      VariabelLeveringstariefContractprijs_3: "gas_price_m3",
      VariabelLeveringstariefContractprijs_9: "electricity_price_kwh",
    },
  },
  {
    table: "85968NED",
    name: "gov_finance",
    columns: {
      Overheidsinkomsten_1: "gov_revenue",
      Overheidsuitgaven_2: "gov_spending",
      Overheidssaldo_3: "gov_balance",
      OverheidsschuldEMU_4: "gov_debt_emu",
      CollectieveLasten_5: "collective_burden",
      Overheidsconsumptie_6: "gov_consumption",
    },
  },
  {
    table: "85162NED",
    name: "household_debt",
    dims: { EigenaarBewoner: "Totaal", KenmerkenVanHuishoudens: "Particuliere huishoudens" },
    columns: {
      GemiddeldeHypotheekschuldEigenWoning_2: "mortgage_debt_avg_k",
      GemiddeldeWaardeEigenWoning_3: "home_value_avg_k",
      HypotheekschuldWoningwaarde_6: "ltv_ratio",
      HypotheekschuldBrutoInkomen_7: "debt_to_income",
    },
  },
  {
    table: "85880NED",
    name: "gdp",
    slices: [
      { dims: { SoortMutaties: "Volume, t.o.v. zelfde periode vorig jaar" }, prefix: "yoy_", only: ["BrutoBinnenlandsProduct_2", "Totaal_1", "ConsumptieHuishoudens"] },
      { dims: { SoortMutaties: "Volume, t.o.v. voorgaande periode" }, prefix: "qoq_", only: ["BrutoBinnenlandsProduct_2", "Totaal_1"] },
    ],
    columns: {
      BrutoBinnenlandsProduct_2: "gdp_growth",
      Totaal_1: "final_expenditure_growth",
    },
  },
];

// Regional annual indicators from 70072ned (Regionale kerncijfers Nederland). Output: social_province_year.csv
export const REGIONAL = {
  table: "70072ned",
  indicators: {
    TotaleBevolking_1: "population",
    k_0Tot15Jaar_4: "age_0_15",
    k_15Tot25Jaar_5: "age_15_24",
    k_25Tot45Jaar_6: "age_25_44",
    k_45Tot65Jaar_7: "age_45_64",
    k_65Tot80Jaar_8: "age_65_79",
    k_80JaarOfOuder_9: "age_80_plus",
    Nederland_14: "origin_nl",
    EuropaExclusiefNederland_15: "origin_eu",
    BuitenEuropa_16: "origin_non_eu",
    ZeerSterkStedelijk_22: "urban_very_strong",
    BuitenEuropa_21: "origin_non_eu_excl_west",
    SterkStedelijk_23: "urban_strong",
    MatigStedelijk_24: "urban_moderate",
    WeinigStedelijk_25: "urban_low",
    NietStedelijk_26: "urban_none",
    Bevolkingsdichtheid_27: "pop_density",
    LevendGeborenKinderen_28: "births",
    Overledenen_30: "deaths",
    VestigingUitAndereGemeente_39: "internal_in_moves",
    VertrekNaarAndereGemeente_40: "internal_out_moves",
    Immigratie_44: "immigration",
    Emigratie_45: "emigration",
    TotaalParticuliereHuishoudens_51: "households_total",
    Eenpersoonshuishoudens_52: "households_single",
    GemiddeldeHuishoudensgrootte_58: "household_size",
    Woningvoorraad_59: "housing_stock",
    NieuwbouwWoningen_60: "new_dwellings",
    GemiddeldeWOZWaardeVanWoningen_63: "woz_k_eur",
    Koopwoningen_64: "owner_occupied_pct",
    HuurwoningenTotaal_65: "rental_pct",
    BasisonderwijsVmboMbo1_82: "edu_low_pct",
    HavoVwoMbo24_83: "edu_mid_pct",
    HboWo_84: "edu_high_pct",
    TotaalBanen_85: "jobs_total_k",
    ALandbouwBosbouwEnVisserij_86: "jobs_agriculture_k",
    BFNijverheidEnEnergie_87: "jobs_industry_k",
    GNCommercieleDienstverlening_88: "jobs_commercial_k",
    OUNietCommercieleDienstverlening_89: "jobs_noncommercial_k",
    ParticuliereHuishoudensExclStudenten_95: "hh_income_mean_k_eur",
    TypeEenpersoonshuishouden_96: "hh_income_single_k_eur",
    TypePaarMetKindEren_99: "hh_income_couple_kids_k_eur",
    UitkeringsontvangersTotaal_125: "benefit_recipients_total",
    Werkloosheid_128: "benefit_unemployment",
    BijstandTotDeAOWLeeftijd_131: "benefit_social_assistance",
    ArbeidsongeschiktheidTotaal_132: "benefit_disability",
    AOW_136: "benefit_pension",
    Rundvee_146: "cattle",
    Varkens_150: "pigs",
    Kippen_151: "chickens",
    Stikstofuitscheiding_165: "nitrogen_excretion_kg_ha",
    Fosfaatuitscheiding_166: "phosphate_excretion_kg_ha",
    PersonenautoSRelatief_171: "cars_per_1000",
  },
};

// Additional regional tables (province level, mostly annual; some quarterly/monthly).
export const REGIONAL_EXTRA = [
  {
    table: "85924NED",
    name: "regional_accounts",
    columns: {
      BbpMarktprijzen_1: "regional_gdp_mln_eur",
      BbpPerInwoner_2: "regional_gdp_per_capita",
      BbpVolumemutaties_3: "regional_gdp_volume_growth",
      ArbeidsjarenTotaal_7: "regional_jobs_fte_k",
    },
  },
  {
    table: "85036NED",
    name: "woz",
    dims: { Eigendom: "Totaal" },
    columns: { GemiddeldeWOZWaardeVanWoningen_1: "woz_check_k_eur" },
  },
  {
    table: "83648NED",
    name: "crime",
    dims: { SoortMisdrijf: "Misdrijven, totaal" },
    columns: {
      TotaalGeregistreerdeMisdrijven_1: "crime_total",
      GeregistreerdeMisdrijvenPer1000Inw_3: "crime_per_1000",
      TotaalOpgehelderdeMisdrijven_4: "crime_cleared",
    },
  },
  {
    table: "86453NED",
    name: "poverty",
    dims: { PersoonsEnHuishoudenskenmerken: "Totaal personen" },
    columns: {
      PersonenTotaal_1: "persons_total",
      PersonenArm_2: "persons_poverty_k",
      PersonenLangdurigArm_3: "persons_longterm_poverty_k",
    },
  },
  {
    table: "85525NED",
    name: "education",
    dims: { Geslacht: "Totaal mannen en vrouwen", Leeftijd: "15 tot 75 jaar" },
    columns: {
      Bevolking_1: "edu_population_15_75",
      k_1BasisonderwijsVmboMbo1_2: "edu_low_pct_check",
      k_2HavoVwoMbo24_3: "edu_mid_pct_check",
      k_3HboWo_4: "edu_high_pct_check",
    },
  },
  {
    table: "83978NED",
    name: "consumer_confidence_region",
    columns: {
      Consumentenvertrouwen_1: "consumer_confidence_regional",
      EconomischKlimaat_2: "economic_climate_regional",
      Koopbereidheid_3: "buying_willingness_regional",
    },
  },
  {
    table: "85614NED",
    name: "business_confidence_region",
    dims: {
      Marges: "Waarde",
      SectorBranchesSBI2008: "Totaal (ex. financieel of nutsbedrijven)",
      Seizoencorrectie: "Seizoengecorrigeerde cijfers",
    },
    columns: {
      Ondernemersvertrouwen_1: "business_confidence_regional",
      OntwikkelingEconomischKlimaat_2: "business_climate_regional",
      VerwachtingEconomischKlimaat_3: "business_expectation_regional",
    },
  },
  {
    table: "86286NED",
    name: "housing_stock",
    dims: { StatusVanBewoning: "Totaal" },
    columns: {
      TotaleWoningvoorraad_1: "housing_stock_check",
      Koopwoningen_2: "owner_occupied_homes",
      TotaalHuurwoningen_3: "rental_homes",
    },
  },
];
