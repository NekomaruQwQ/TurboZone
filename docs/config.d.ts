/** Integer client-area dimensions from 1 through 16,384 physical pixels. */
export type Size = [width: number, height: number];

/**
 * Complete TurboZone configuration.
 * Unknown fields in any part of the configuration are rejected. */
export interface Config {
    /**
     * Rules that matches from highest priority to lowest, and then
     * by declaration order for ties.
     * Invalid rules do not reject the complete configuration. */
    rules?: Rule[];
}

export interface Rule {
    /**
     * Required unique identifier, also used in persistent UI section
     * identity.
     * Runtime validation applies: /^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$/ */
    name: string;

    /**
     * Higher priorities win; defaults to zero, with declaration order
     * breaking ties. */
    priority?: number;

    program?: ProgramFilter;
    window?: WindowFilter;

    /** Enables moving for the window. */
    move?: boolean;
    /** Resize options for the window. */
    resize?: ResizeOptions;
}

export type ResizeOptions =
    | boolean
    | Size
    | { exact: Size; }
    | {
        /** Primary target; rejected if outside min/max. */
        default?: Size;
        /** Inclusive minimum for the default and menu choices. */
        min?: Size;
        /** Inclusive maximum for the default and menu choices;
         * rejected if smaller than min. */
        max?: Size;
    };

/** Program filters shared by serialization and direct matching. */
export interface ProgramFilter {
    /** Matches the case-insensitive program filename. */
    name?: Pattern;
    /** Matches the case-insensitive program path using forward slashes. */
    path?: Pattern;
}

/** Window filters shared by serialization and direct matching. */
export interface WindowFilter {
    /** Matches the case-sensitive window title. */
    title?: Pattern;
    /** Matches windows with an inclusive minimum client-area size. */
    min?: Size;
    /** Matches windows with an inclusive maximum client-area size. */
    max?: Size;
}

/**
 * String patterns for program and window filters.
 * Glob patterns and Regexes are planned but not yet supported. */
export type Pattern =
    /** Matches the exact string. */
    | string
    /** Matches all of the specified constraints. */
    | {
        /** Literal prefix; empty means omitted. */
        starts_with?: string;
        /** Literal suffix; empty means omitted. */
        ends_with?: string;
        /** Literal substring; empty means omitted. */
        contains?: string;
    };
