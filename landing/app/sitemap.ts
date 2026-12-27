import type { MetadataRoute } from "next";
import { LANGUAGES } from "@/core/language";
import { addressIn, TRANSLATED_ADDRESSES } from "@/core/site";

export default function sitemap(): MetadataRoute.Sitemap {
  return LANGUAGES.map((language) => ({
    url: addressIn(language),
    alternates: { languages: TRANSLATED_ADDRESSES },
  }));
}
