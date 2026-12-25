"""Builds the landing page in Spanish and English at target/site.

Usage: python site/build.py

Texts come from site/locales. The names and explanations of each item come from the
translations of the application, so that both always say the same.
"""

import html
import json
import re
import shutil
import tomllib
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
APP = ROOT / "app"
OUT = ROOT / "target" / "site"

REPOSITORY = "https://github.com/felagos/cleaning-app"
# Where each language is served, from the root of the site.
PAGES = {"es": "index.html", "en": "en/index.html"}

PLACEHOLDER = re.compile(r"\{\{(?:(\w+):)?([\w./-]+)\}\}")


def flatten(node, prefix=""):
    for key, value in node.items():
        if isinstance(value, dict):
            yield from flatten(value, f"{prefix}{key}.")
        else:
            yield f"{prefix}{key}", value


def read_texts(path):
    return dict(flatten(json.loads(path.read_text(encoding="utf-8"))))


def render(template, language, version):
    page = PAGES[language]
    other = next(l for l in PAGES if l != language)
    base = "../" * page.count("/")
    texts = read_texts(SITE / "locales" / f"{language}.json")
    app = read_texts(APP / "crates" / "i18n" / "locales" / f"{language}.json")
    values = {
        "lang": language,
        "otherLang": other,
        "base": base,
        "otherPage": base + PAGES[other],
        "repository": REPOSITORY,
        "license": f"{REPOSITORY}/blob/master/LICENSE",
        "download": f"{REPOSITORY}/releases/download/v{version}/windows-cleaner-{version}-x64-setup.exe",
        "version": version,
    }
    used = set()

    def replace(match):
        source, key = match.groups()
        if source == "icon":
            return (SITE / "assets" / "icons" / f"{key}.svg").read_text(encoding="utf-8").strip()
        if source == "app":
            return html.escape(app[key])
        if source == "site":
            return html.escape(values[key])
        used.add(key)
        return html.escape(texts[key].replace("{name}", app["app.name"]))

    result = PLACEHOLDER.sub(replace, template)
    if unused := texts.keys() - used:
        raise SystemExit(f"Unused texts in {language}.json: {', '.join(sorted(unused))}")
    return result


def main():
    version = tomllib.loads((APP / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    template = (SITE / "template.html").read_text(encoding="utf-8")
    pages = {page: render(template, language, version) for language, page in PAGES.items()}
    shutil.copytree(SITE / "assets", OUT / "assets", ignore=shutil.ignore_patterns("icons"), dirs_exist_ok=True)
    for page, content in pages.items():
        path = OUT / page
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")
    print(OUT / "index.html")


if __name__ == "__main__":
    main()
