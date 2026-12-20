// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
//! User-interface translations.
//!
//! The English (US) text is the key. Each entry gives French (France) and,
//! when it differs, French (Quebec). An empty Quebec string means "same as
//! France". The font is uppercase-only, so every translation is uppercase.
//! Quebec typography: no space before "!" and "?" (a space stays before ":").

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    EnUs,
    EnGb,
    FrFr,
    FrCa,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::EnUs, Lang::EnGb, Lang::FrFr, Lang::FrCa];

    /// Language names are always shown in their own language.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::EnUs => "ENGLISH (US)",
            Lang::EnGb => "ENGLISH (UK)",
            Lang::FrFr => "FRANÇAIS (FRANCE)",
            Lang::FrCa => "FRANÇAIS (QUÉBEC)",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::EnGb => "en-GB",
            Lang::FrFr => "fr-FR",
            Lang::FrCa => "fr-CA",
        }
    }
    pub fn from_code(c: &str) -> Option<Lang> {
        Lang::ALL.iter().copied().find(|l| l.code().eq_ignore_ascii_case(c.trim()))
    }
    pub fn is_french(self) -> bool {
        matches!(self, Lang::FrFr | Lang::FrCa)
    }
    pub fn next(self, d: i32) -> Lang {
        let i = Lang::ALL.iter().position(|l| *l == self).unwrap() as i32;
        Lang::ALL[(i + d).rem_euclid(4) as usize]
    }
}

const GB: &[(&str, &str)] = &[
    ("MIT LICENSE - UNOFFICIAL FAN PORT", "MIT LICENCE - UNOFFICIAL FAN PORT"),
    ("C = COLOR   B = SOLID/BACKGROUND", "C = COLOUR   B = SOLID/BACKGROUND"),
];

pub fn tr(lang: Lang, s: &'static str) -> &'static str {
    match lang {
        Lang::EnUs => s,
        Lang::EnGb => GB.iter().find(|e| e.0 == s).map(|e| e.1).unwrap_or(s),
        Lang::FrFr | Lang::FrCa => FR
            .iter()
            .find(|e| e.0 == s)
            .map(|e| if lang == Lang::FrCa && !e.2.is_empty() { e.2 } else { e.1 })
            .unwrap_or(s),
    }
}

// (English key, French (France), French (Quebec) or "" when identical)
const FR: &[(&str, &str, &str)] = &[
    // ---- title screen
    ("ORIGINAL GAME BY BILL BUDGE (1982)", "JEU ORIGINAL DE BILL BUDGE (1982)", ""),
    ("FOR THE APPLE II", "POUR L'APPLE II", ""),
    ("RUST PORT BY STORMWINDSKY (2026)", "PORTAGE RUST PAR STORMWINDSKY (2026)", ""),
    ("MIT LICENSE - UNOFFICIAL FAN PORT", "LICENCE MIT - PORTAGE NON OFFICIEL", ""),
    ("PRESS ANY KEY OR CLICK", "APPUYEZ SUR UNE TOUCHE OU CLIQUEZ", ""),
    // ---- status messages
    ("DRAG PARTS ONTO THE TABLE", "GLISSEZ DES PIÈCES SUR LA TABLE", ""),
    ("BACK TO THE WORKSHOP", "RETOUR À L'ATELIER", ""),
    ("SOUND OFF", "SON COUPÉ", ""),
    ("SOUND ON", "SON ACTIVÉ", ""),
    ("NEW EMPTY TABLE", "NOUVELLE TABLE VIDE", ""),
    ("WALL: SOLID", "MUR : SOLIDE", ""),
    ("WALL: BACKGROUND ONLY", "MUR : DÉCOR SEUL", ""),
    ("PART REMOVED", "PIÈCE RETIRÉE", ""),
    ("WALL REMOVED", "MUR RETIRÉ", ""),
    ("SAVED", "ENREGISTRÉ", ""),
    ("SAVE FAILED", "ENREGISTREMENT IMPOSSIBLE", ""),
    ("LOADED", "CHARGÉ", ""),
    ("LOAD FAILED", "CHARGEMENT IMPOSSIBLE", ""),
    ("LOADED STARTER TABLE", "TABLE DE DÉPART CHARGÉE", ""),
    // ---- tool tips
    ("HAND: MOVE PARTS", "MAIN : DÉPLACER LES PIÈCES", ""),
    ("PLIERS: REMOVE PARTS", "PINCE : RETIRER LES PIÈCES", ""),
    ("SETTINGS", "PARAMÈTRES", ""),
    ("SCORE AND SOUND", "SCORE ET SON", "POINTAGE ET SON"),
    ("WIRING (AND GATES)", "CÂBLAGE (LOGIQUE)", ""),
    ("DISK: SAVE / LOAD", "ENREGISTRER / CHARGER", ""),
    ("PLAY THE TABLE", "JOUER LA TABLE", ""),
    // ---- parts
    ("PLUNGER", "LANCEUR", ""),
    ("LEFT FLIPPER", "FLIPPER GAUCHE", "PALETTE GAUCHE"),
    ("RIGHT FLIPPER", "FLIPPER DROIT", "PALETTE DROITE"),
    ("BALL", "BILLE", "BALLE"),
    ("LEFT SLINGSHOT", "SLINGSHOT GAUCHE", "LANCE-PIERRE GAUCHE"),
    ("RIGHT SLINGSHOT", "SLINGSHOT DROIT", "LANCE-PIERRE DROIT"),
    ("KICKER VERTICAL", "KICKER VERTICAL", "PERCUTEUR VERTICAL"),
    ("KICKER HORIZONTAL", "KICKER HORIZONTAL", "PERCUTEUR HORIZONTAL"),
    ("TARGET 1", "CIBLE 1", ""),
    ("TARGET 2", "CIBLE 2", ""),
    ("TARGET 3", "CIBLE 3", ""),
    ("TARGET 4", "CIBLE 4", ""),
    ("TARGET 5", "CIBLE 5", ""),
    ("TARGET 6", "CIBLE 6", ""),
    ("SMALL LEFT FLIPPER", "PETIT FLIPPER GAUCHE", "PETITE PALETTE GAUCHE"),
    ("SMALL RIGHT FLIPPER", "PETIT FLIPPER DROIT", "PETITE PALETTE DROITE"),
    ("WALL BLOCK", "BLOC DE MUR", ""),
    ("WALL BAR 1", "BARRE DE MUR 1", ""),
    ("WALL BAR 2", "BARRE DE MUR 2", ""),
    ("WALL SLANT 1", "MUR OBLIQUE 1", ""),
    ("WALL SLANT 2", "MUR OBLIQUE 2", ""),
    ("GUIDE POST 1", "PLOT DE GUIDAGE 1", "POTEAU GUIDE 1"),
    ("GUIDE POST 2", "PLOT DE GUIDAGE 2", "POTEAU GUIDE 2"),
    ("GUIDE POST 3", "PLOT DE GUIDAGE 3", "POTEAU GUIDE 3"),
    ("GATE UP-ONLY A", "CLAPET MONTANT A", ""),
    ("GATE UP-ONLY B", "CLAPET MONTANT B", ""),
    ("GATE RIGHT-ONLY", "CLAPET VERS DROITE", ""),
    ("GATE LEFT-ONLY", "CLAPET VERS GAUCHE", ""),
    ("DROP TARGETS H", "CIBLES ESCAMOTABLES H", ""),
    ("DROP TARGETS V", "CIBLES ESCAMOTABLES V", ""),
    ("CUP", "COUPELLE", ""),
    ("HOLE TRAP", "TROU PIÈGE", "TROU-PIÈGE"),
    ("SPINNER", "SPINNER", "TOURNIQUET"),
    ("MAGNET", "AIMANT", ""),
    // ---- settings panel
    ("GRAVITY", "GRAVITÉ", ""),
    ("GAME SPEED", "VITESSE DU JEU", ""),
    ("BUMPER KICK", "POUSSÉE BUMPER", ""),
    ("ELASTICITY", "ÉLASTICITÉ", ""),
    ("LANGUAGE", "LANGUE", ""),
    // ---- score & sound panel
    ("SELECT A PART ON THE TABLE FIRST", "SÉLECTIONNEZ D'ABORD UNE PIÈCE SUR LA TABLE", ""),
    ("POINTS", "POINTS", ""),
    ("SOUND", "SON", ""),
    ("0 = SILENT", "0 = SILENCE", ""),
    // ---- wiring panel
    ("WIRING", "CÂBLAGE", ""),
    // ---- disk panel
    ("DISK", "FICHIERS", ""),
    ("STARTER TABLE", "TABLE DE DÉPART", ""),
    ("NO SAVED TABLES", "AUCUNE TABLE ENREGISTRÉE", ""),
    ("NAME + ENTER", "NOM + ENTRÉE", ""),
    ("SAVE AS...", "ENREGISTRER SOUS", ""),
    ("NEW", "NOUVELLE TABLE", ""),
    ("SAVE", "ENREGISTRER", ""),
    // ---- quit dialog
    ("QUIT THE WORKSHOP?", "QUITTER L'ATELIER ?", "QUITTER L'ATELIER?"),
    ("Y = YES   N = NO", "O = OUI   N = NON", ""),
    // ---- new game dialog
    ("NEW GAME", "NOUVELLE PARTIE", ""),
    ("PLAYERS", "JOUEURS", ""),
    ("BALLS", "BILLES", "BALLES"),
    ("START", "JOUER", ""),
    ("ENTER = START", "ENTRÉE = JOUER", ""),
    // ---- in-game HUD
    ("PLAYER", "JOUEUR", ""),
    ("OF", "SUR", ""),
    ("BALL BONUS", "BONUS DE LA BILLE", "BONUS DE LA BALLE"),
    ("NO BALL ON TABLE!", "AUCUNE BILLE !", "AUCUNE BALLE!"),
    ("ADD A BALL PART", "AJOUTEZ UNE BILLE", "AJOUTEZ UNE BALLE"),
    ("GAME OVER", "PARTIE TERMINÉE", ""),
    ("ENTER = WORKSHOP", "ENTRÉE = ATELIER", ""),
    ("Z / FLIPPERS", "Z / FLIPPERS", "Z / PALETTES"),
    ("SPACE PLUNGER", "ESPACE LANCEUR", ""),
    ("ESC WORKSHOP", "ÉCHAP ATELIER", ""),
    // ---- help screen
    ("HOW TO BUILD", "CONSTRUIRE UNE TABLE", ""),
    ("DRAG PARTS FROM THE BIN TO THE TABLE", "GLISSEZ LES PIÈCES DU BAC À LA TABLE", ""),
    ("DROP A PART BACK IN THE BIN TO REMOVE IT", "PIÈCE DÉPOSÉE DANS LE BAC = RETIRÉE", ""),
    ("DEL REMOVES THE SELECTED PART/WALL", "SUPPR RETIRE LA PIÈCE OU LE MUR", ""),
    ("WALLS: DRAG THE CORNER HANDLES,", "MURS : GLISSEZ LES POIGNÉES D'ANGLE,", ""),
    ("SHIFT+CLICK EDGE ADDS A CORNER,", "MAJ+CLIC SUR UN CÔTÉ AJOUTE UN ANGLE,", ""),
    ("RIGHT CLICK A CORNER REMOVES IT,", "CLIC DROIT SUR UN ANGLE LE RETIRE,", ""),
    ("C = COLOR   B = SOLID/BACKGROUND", "C = COULEUR   B = SOLIDE/DÉCOR", ""),
    ("ARROW KEYS NUDGE THE SELECTION", "LES FLÈCHES DÉPLACENT LA SÉLECTION", ""),
    ("S = SAVE   L = LOAD", "S : ENREGISTRER   L : CHARGER", ""),
    ("N = NEW TABLE   F2 = SOUND ON/OFF", "N : NOUVELLE TABLE   F2 : SON", ""),
    ("P = PLAY THE TABLE", "P : JOUER LA TABLE", ""),
    ("WIRING: CLICK A SLOT,", "CÂBLAGE : CLIQUEZ UN EMPLACEMENT,", ""),
    ("THEN CLICK A PART", "PUIS UNE PIÈCE DE LA TABLE", ""),
    ("PLAYING", "PENDANT LA PARTIE", ""),
    ("Z / LEFT = LEFT FLIPPER", "Z / FLÈCHE GAUCHE : FLIPPER GAUCHE", "Z / FLÈCHE GAUCHE : PALETTE GAUCHE"),
    ("/ OR RIGHT = RIGHT FLIPPER", "/ OU FLÈCHE DROITE : FLIPPER DROIT", "/ OU FLÈCHE DROITE : PALETTE DROITE"),
    ("SPACE / DOWN = PLUNGER (HOLD, RELEASE)", "ESPACE / BAS : LANCEUR (MAINTENIR)", ""),
    ("ESC = BACK TO THE WORKSHOP", "ÉCHAP : RETOUR À L'ATELIER", ""),
];
