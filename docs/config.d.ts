/** Integer client-area dimensions from 1 through 16,384 physical pixels. */
export type Size = [width: number, height: number];

/**
 * Complete TurboZone configuration.
 * Unknown fields in any part of the configuration are rejected. */
export interface Config {
    /**
     * Rules that match from highest priority to lowest, then by
     * declaration order for ties.
     * Invalid rules do not reject the complete configuration. */
    rules?: Rule[];
}

/** One rule pairing filters with the actions they enable. */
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

    /** Program filters. */
    program?: ProgramFilter;
    /** Window filters. */
    window?: WindowFilter;

    /**
     * Enables moving the window, currently only through the "center"
     * button; defaults to true. */
    move?: boolean;
    /** Resize options for the window. */
    resize?: ResizeOptions;
}

/** Resize behavior: disabled, an exact target, or a size selector. */
export type ResizeOptions =
    /** `false` disables resizing; `true` enables the selector without bounds. */
    | boolean
    /** Shorthand for a selector with only a default and no bounds. */
    | Size
    /** Exact target size; disables the selector. */
    | { exact: Size; }
    /**
     * Selector with an optional default and inclusive bounds; omitted
     * bounds are unrestricted. */
    | {
        /** Primary target; rejected if outside min/max. */
        default?: Size;
        /** Inclusive minimum for the default and menu choices. */
        min?: Size;
        /** Inclusive maximum for the default and menu choices;
         * rejected if smaller than min on either axis. */
        max?: Size;
    };

/** Program filters; every specified pattern must match. */
export interface ProgramFilter {
    /** Matches the program filename case-insensitively. */
    name?: Pattern;
    /** Matches the full program path case-insensitively, using forward slashes. */
    path?: Pattern;
}

/** Window filters; every specified filter must match. */
export interface WindowFilter {
    /** Matches the window title case-sensitively. */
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
    /** Matches all of the specified constraints; at least one must be nonempty. */
    | {
        /** Literal prefix; empty means omitted. */
        starts_with?: string;
        /** Literal suffix; empty means omitted. */
        ends_with?: string;
        /** Literal substring; empty means omitted. */
        contains?: string;
    };
