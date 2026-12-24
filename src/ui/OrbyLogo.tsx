import React from "react";

interface OrbyLogoProps {
  size?: number;
  withWordmark?: boolean;
  withTagline?: boolean;
  monochrome?: boolean;
}

export const OrbyLogo: React.FC<OrbyLogoProps> = ({
  size = 32,
  withWordmark = false,
  withTagline = false,
  monochrome = false,
}) => {
  const blue = monochrome ? "currentColor" : "#1685FF";
  const cyan = monochrome ? "currentColor" : "#00D4FF";
  const core = monochrome ? "currentColor" : "#F4F7FF";

  return (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 10 }}>
      <svg
        width={size}
        height={size}
        viewBox="0 0 64 64"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-label="OrbyNotes orbital emblem"
      >
        <rect
          x="3"
          y="3"
          width="58"
          height="58"
          rx="16"
          fill={monochrome ? "transparent" : "#0D172B"}
          stroke={monochrome ? "currentColor" : "#243758"}
          strokeWidth="2"
        />
        <ellipse
          cx="32"
          cy="32"
          rx="20"
          ry="11"
          transform="rotate(-28 32 32)"
          stroke={blue}
          strokeWidth="3.5"
          strokeLinecap="round"
        />
        <ellipse
          cx="32"
          cy="32"
          rx="20"
          ry="11"
          transform="rotate(28 32 32)"
          stroke={cyan}
          strokeWidth="3"
          strokeLinecap="round"
        />
        <circle cx="32" cy="32" r="5.5" fill={core} />
        <circle cx="49" cy="23" r="3" fill={cyan} />
      </svg>
      {withWordmark && (
        <span style={{ display: "flex", flexDirection: "column", lineHeight: 1.15 }}>
          <span className="ds-card-title" style={{ fontSize: Math.max(14, Math.round(size * 0.45)), fontWeight: 700 }}>
            OrbyNotes
          </span>
          {withTagline && (
            <span className="ds-caption" style={{ fontSize: 10.5 }}>
              Capture • Organize • Learn • Achieve
            </span>
          )}
        </span>
      )}
    </span>
  );
};
