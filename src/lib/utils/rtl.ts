/**
 * RTL (Right-to-Left) utilities for handling text direction in the application.
 *
 * These utilities help manage RTL languages like Arabic, Hebrew, Persian, and Urdu.
 * They work with the i18n system to automatically update HTML attributes when
 * the language changes.
 */
import { LANGUAGE_METADATA } from "@/i18n/languages";

/**
 * Check if a language code is RTL (Right-to-Left)
 * @param langCode - The language code (e.g., 'ar', 'en', 'he')
 * @returns true if the language is RTL, false otherwise
 */
export const isRTLLanguage = (langCode: string): boolean => {
  if (!langCode) return false;
  const code = langCode.split("-")[0].toLowerCase();
  return LANGUAGE_METADATA[code]?.direction === "rtl";
};

/**
 * Get the text direction ('ltr' or 'rtl') for a language
 * @param langCode - The language code (e.g., 'ar', 'en', 'he')
 * @returns 'rtl' if RTL language, 'ltr' otherwise
 */
export const getLanguageDirection = (langCode: string): "ltr" | "rtl" => {
  return isRTLLanguage(langCode) ? "rtl" : "ltr";
};

/**
 * Direction for a block of transcribed text. `dir="auto"` only looks at the
 * first strong character, so a mostly-Urdu sentence that opens with an English
 * word would be laid out left to right. Compare how much of each script the
 * text actually holds instead.
 */
const RTL_CHARS = /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]/g;
const LTR_CHARS =
  /[A-Za-z\u00C0-\u024F\u0400-\u052F\u0900-\u0DFF\u0E00-\u0E7F]/g;

export const getTextDirection = (text: string): "ltr" | "rtl" => {
  const rtl = text.match(RTL_CHARS)?.length ?? 0;
  const ltr = text.match(LTR_CHARS)?.length ?? 0;
  return rtl > ltr ? "rtl" : "ltr";
};

/**
 * Update the HTML document's dir attribute
 * @param dir - The direction ('ltr' or 'rtl')
 */
export const updateDocumentDirection = (dir: "ltr" | "rtl"): void => {
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("dir", dir);
  }
};

/**
 * Update the HTML document's lang attribute
 * @param lang - The language code (e.g., 'ar', 'en')
 */
export const updateDocumentLanguage = (lang: string): void => {
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("lang", lang);
  }
};

/**
 * Initialize RTL support for the current document
 * Should be called when the app initializes and when language changes
 * @param langCode - The current language code
 */
export const initializeRTL = (langCode: string): void => {
  const dir = getLanguageDirection(langCode);
  updateDocumentDirection(dir);
  updateDocumentLanguage(langCode);
};
