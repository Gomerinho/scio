import { convertFileSrc } from "@tauri-apps/api/core";

const IN_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const BASE = IN_TAURI ? convertFileSrc("", "scio-icon") : null;

export const DDRAGON = BASE === null ? "https://ddragon.leagueoflegends.com/cdn" : `${BASE}ddragon`;
export const CDRAGON = BASE === null ? "https://raw.communitydragon.org/latest" : `${BASE}cdragon`;
