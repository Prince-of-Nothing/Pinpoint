# Assets Directory

This directory contains visual assets referenced throughout the documentation.

## Structure

The image and video files are not stored in git. They are attached to the GitHub release [v3.0.0](https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v3.0.0), and the docs link to them there. The file names below are the release asset names.

- **`presentation/`** - Report screenshots, architecture diagrams and the demo video
- **Root `*.png`** - Native and web app screenshots referenced by the UI docs

Do not commit new binaries to git. Attach them to a release and link to them.

## Adding Assets

### From Figma
1. Open the [Pinpoint Figma file](https://www.figma.com/design/BqFYN5OtLLti55TAtB8xPX/Untitled)
2. Select the frame or component you want to export
3. In the right sidebar, click "Export"
4. Choose PNG or SVG format (SVG preferred for diagrams, PNG for UI screens)
5. Save to the appropriate subdirectory with a descriptive name
6. Reference in markdown using: `![Description](https://github.com/Prince-of-Nothing/Pinpoint/releases/download/v3.0.0/app-map.png)`

### Naming Convention
- Use lowercase with hyphens: `location-sharing-flow.png`
- Include version/date if iterating: `auth-flow-v2-2024-09.png`
- Be descriptive but concise

## Current Assets

The screenshots and diagrams used by the report are in `presentation/`; the
native and web app screenshots are at the top level.

**Note:** Due to repository size constraints, consider:
- Using SVG for diagrams where possible
- Compressing PNGs with tools like `pngquant` or `tinypng`
- Linking to external hosting (e.g., GitHub Releases, CDN) for large image sets
- Keeping only essential diagrams in-repo; link to Figma for comprehensive views

## Referencing in Documentation

```markdown
*Location Sharing Flow: the diagram is not in the repository yet.*
*Figure 1: Sequence diagram showing the location sharing initiation flow.*
```

Always include:
- Alt text describing the image content
- A figure caption below the image
- Context explaining what the reader should notice
