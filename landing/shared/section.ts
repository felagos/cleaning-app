import type { ReactNode } from "react";
import type { Page } from "@/core/page";

/** What every section of the page receives. */
export type SectionProps = { page: Page };

/** A section is a component that only needs the page. */
export type Section = (props: SectionProps) => ReactNode;
