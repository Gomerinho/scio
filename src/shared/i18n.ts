import { createRoot, createSignal } from "solid-js";

import type { Language } from "./types";

const EN: Readonly<Record<string, string>> = {
  "En jeu": "In game",
  "Débrief": "Debrief",
  "Paramètres": "Settings",
  "Veille": "Idle",
  "Client LoL": "LoL client",
  "En partie": "In game",
  "Aucun mode": "No mode",
  "Draft Normale": "Normal Draft",
  "Gold & Menace": "Gold & Threat",
  "Objectifs": "Objectives",
  "Chargement de la partie": "Loading the game",
  "Pas de sélection des champions en cours": "No champion select in progress",
  "L'overlay s'affichera tout seul dès ton arrivée sur la carte.": "The overlay will show up as soon as you load into the map.",
  "Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection.":
    "Queue up: your matchup, runes and build will appear here during champion select.",
  "Langue": "Language",
  "Overlay & Affichage": "Overlay & Display",
  "Couche IA Rapide (Second Avis)": "Fast AI layer (second opinion)",
  "Ton champion pool": "Your champion pool",
  "Sources méta": "Meta sources",
  "Actualiser": "Refresh",
  "Mises à jour": "Updates",
  "Explorateur de builds": "Build explorer",
  "Prépare un champion ou un matchup avant la sélection.": "Prepare a champion or matchup before champion select.",
  "Champion": "Champion",
  "Adversaire (optionnel)": "Opponent (optional)",
  "Rôle": "Role",
  "Explorer": "Explore",
  "Chargement de la méta…": "Loading meta…",
  "Copier timers": "Copy timers",
  "Copié": "Copied",
};

const [language, setLanguage] = createRoot(() => createSignal<Language>("fr"));

export { language, setLanguage };

export function t(fr: string): string {
  return language() === "en" ? (EN[fr] ?? fr) : fr;
}
