//! Inline SVG icons matching Peeklet's exact GPUI-verified SVG format
//! (`width="1em" height="1em" viewBox="0 0 24 24"` + transparent bounds path + `currentColor`).
//! Always apply `.text_color(rgba(...))` directly on the `gpui::svg()` element.

pub const ICON_HOME: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M13 13.503h-2a1.5 1.5 0 0 0-1.5 1.5v5.498a.994.994 0 0 1-1.001.997c-2.326-.024-3.618-.165-4.474-1.02C3 19.451 3 17.801 3 14.501v-2.51c0-1.681 0-2.522.356-3.25c.356-.727 1.02-1.243 2.346-2.276l2-1.555C9.767 3.305 10.8 2.502 12 2.502s2.233.803 4.298 2.409l2 1.555c1.327 1.033 1.99 1.549 2.346 2.276c.356.728.356 1.569.356 3.25v2.51c0 3.3 0 4.95-1.025 5.975c-.856.856-2.148.997-4.474 1.02a.994.994 0 0 1-1.001-.996v-5.498a1.5 1.5 0 0 0-1.5-1.5" />
</svg>"#;

pub const ICON_CPU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M12 5a3 3 0 1 0-6 0c0 .524-.338 1.062-.823 1.26a3.5 3.5 0 0 0-1.771 4.877c.29.547.151 1.386-.3 1.81A3.5 3.5 0 0 0 5.5 19c.263 0 .497.238.54.498A3 3 0 0 0 12 19" />
		<path d="M12 5a3 3 0 1 1 6 0c0 .524.338 1.062.823 1.26a3.5 3.5 0 0 1 1.771 4.877c-.29.547-.151 1.386.3 1.81A3.5 3.5 0 0 1 18.5 19c-.263 0-.497.238-.54.498A3 3 0 0 1 12 19" />
		<path d="M12 10.125V12m0 0v1.875M12 12h-1.5m1.5 0h1.5m1.5 0l-1.301-.434a2 2 0 0 1-1.265-1.265L12 9l-.434 1.301a2 2 0 0 1-1.265 1.265L9 12l1.301.434a2 2 0 0 1 1.265 1.265l.434 1.3l.434-1.3a2 2 0 0 1 1.265-1.265z" />
	</g>
</svg>"#;

pub const ICON_SPEAKERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M8.5 3.708A2.5 2.5 0 0 0 6 8m-2.625 8.5C2.615 16.5 2 15.859 2 15.068c0-1.61 1.667-3.219 4.5-3.528m9-7.832A2.5 2.5 0 0 1 18 8m2.625 8.5c.76 0 1.375-.642 1.375-1.433c0-1.609-1.666-3.218-4.5-3.527" />
		<circle cx="12" cy="8.5" r="3" />
		<path d="M12 14.5c-3.75 0-6 2.143-6 4.286c0 .947.672 1.714 1.5 1.714h9c.828 0 1.5-.767 1.5-1.714c0-2.143-2.25-4.286-6-4.286" />
	</g>
</svg>"#;

pub const ICON_DIARIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m13.5 22l.232-1.155a2 2 0 0 1 1.612-1.576l.812-.145c1.058-.198 1.749-1.185 1.543-2.204l-.373-1.845l1.459-1.081a.52.52 0 0 0 .081-.77l-2.114-2.256c-.245-.261-.407-.585-.524-.924c-.703-2.02-3.087-4.925-7.996-3.788c-5.155 1.193-5.445 5.743-5.155 7.182c.385 1.903 1.236 3.014 2.108 3.97c1.06 1.163 1.078 2.824.141 4.088L4.952 22M19.5 2.938V4.5m0 0v1.563m0-1.563h-1.25m1.25 0h1.25m1.25 0l-1.084-.361a1.67 1.67 0 0 1-1.055-1.055L19.5 2l-.361 1.084a1.67 1.67 0 0 1-1.055 1.055L17 4.5l1.084.361c.498.166.889.557 1.055 1.055L19.5 7l.361-1.084a1.67 1.67 0 0 1 1.055-1.055z" />
</svg>"#;

pub const ICON_MIC: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M8 8a3 3 0 1 0 0-6a3 3 0 0 0 0 6m4.735 6c.618 0 1.093-.561.872-1.139a6.002 6.002 0 0 0-11.215 0c-.22.578.254 1.139.872 1.139z" />
</svg>"#;

pub const ICON_VOICE_CLIPS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 3v18M6 7v10m6-11v12m3-9v6m3-8v10m3-6v2M3 11v2" />
</svg>"#;

pub const ICON_RECORD_MIC: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 6.5a4.5 4.5 0 0 1 9 0v5a4.5 4.5 0 1 1-9 0zM11.5 19h-.417A7.18 7.18 0 0 1 4 13m7.5 6h.417A7.18 7.18 0 0 0 19 13m-7.5 6v3" />
</svg>"#;

pub const ICON_RECORD_DESKTOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M18.5 14.5a1.5 1.5 0 1 1-3 0a1.5 1.5 0 0 1 3 0M17 8.125v.125m.25 0a.25.25 0 1 1-.5 0a.25.25 0 0 1 .5 0M6 20H4m2 0a1.5 1.5 0 0 0 1.5-1.5V16H8m-2 4h2.5v-4H8m0 0v4" />
		<path d="M22 15V9c0-1.87 0-2.804-.402-3.5A3 3 0 0 0 20.5 4.402C19.804 4 18.87 4 17 4s-2.804 0-3.5.402A3 3 0 0 0 12.402 5.5C12 6.196 12 7.13 12 9v6c0 1.87 0 2.804.402 3.5a3 3 0 0 0 1.098 1.098C14.196 20 15.13 20 17 20s2.804 0 3.5-.402a3 3 0 0 0 1.098-1.098C22 17.804 22 16.87 22 15M8 4c-2.828 0-4.243 0-5.121.879C2 5.757 2 7.172 2 10s0 4.243.879 5.121C3.757 16 5.172 16 8 16" />
	</g>
</svg>"#;

pub const ICON_LOCK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="5" y="11" width="14" height="9.5" rx="2.5" />
		<path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3" />
	</g>
</svg>"#;

pub const ICON_FLASK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M9 3h6M10 3v5.5L5.2 17.6A2 2 0 0 0 7 20.5h10a2 2 0 0 0 1.8-2.9L14 8.5V3M7.5 14.5h9" />
</svg>"#;

pub const ICON_BRIEFCASE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="3.5" y="7.5" width="17" height="12.5" rx="2.5" />
		<path d="M9 7.5V5.8A1.8 1.8 0 0 1 10.8 4h2.4A1.8 1.8 0 0 1 15 5.8v1.7" />
	</g>
</svg>"#;

pub const ICON_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M20.585 17.156c.443-2.421.47-4.9.082-7.33l-.064-.402a2.16 2.16 0 0 0-2.13-1.818H9.758a.06.06 0 0 1-.059-.06c0-.992-.804-1.796-1.797-1.796h-2.29a2.18 2.18 0 0 0-2.164 1.92l-.273 2.269a23.7 23.7 0 0 0 .217 7.094a2.13 2.13 0 0 0 1.942 1.74l1.514.11c3.43.245 6.874.245 10.304 0l1.638-.118a1.97 1.97 0 0 0 1.795-1.61" />
</svg>"#;

pub const ICON_SPARK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M13.29 3.78L14.64 7.43A3.28 3.28 0 0 0 16.57 9.36L20.22 10.71A1.37 1.37 0 0 1 20.22 13.29L16.57 14.64A3.28 3.28 0 0 0 14.64 16.57L13.29 20.22A1.37 1.37 0 0 1 10.71 20.22L9.36 16.57A3.28 3.28 0 0 0 7.43 14.64L3.78 13.29A1.37 1.37 0 0 1 3.78 10.71L7.43 9.36A3.28 3.28 0 0 0 9.36 7.43L10.71 3.78A1.37 1.37 0 0 1 13.29 3.78Z" />
</svg>"#;

pub const ICON_CODE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M8.5 8L4 12l4.5 4M15.5 8L20 12l-4.5 4M13.5 5.5l-3 13" />
</svg>"#;

pub const ICON_BOOK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M4.5 5.5A2.5 2.5 0 0 1 7 3h12.5v16.5H7A2.5 2.5 0 0 0 4.5 22zM4.5 5.5V20" />
</svg>"#;

pub const ICON_STAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7" d="M12 3.5l2.6 5.3 5.9.9-4.3 4.2 1 5.8L12 17l-5.2 2.7 1-5.8-4.3-4.2 5.9-.9z" />
</svg>"#;

pub const ICON_NOTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M16.5 2v3m-9-3v3M12 2v3m1-1.5h-2c-3.3 0-4.95 0-5.975 1.025S4 7.2 4 10.5V15c0 3.3 0 4.95 1.025 5.975S7.7 22 11 22h2c3.3 0 4.95 0 5.975-1.025S20 18.3 20 15v-4.5c0-3.3 0-4.95-1.025-5.975S16.3 3.5 13 3.5" />
		<path d="M13 3.5h-2c-3.3 0-4.95 0-5.975 1.025S4 7.2 4 10.5V12c0 3.3 0 4.95 1.025 5.975S7.7 19 11 19h2c3.3 0 4.95 0 5.975-1.025S20 15.3 20 12v-1.5c0-3.3 0-4.95-1.025-5.975S16.3 3.5 13 3.5M8 14h4m-4-4h8" />
	</g>
</svg>"#;

pub const ICON_PLUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12.001 4.001v16m8-8h-16" />
</svg>"#;

pub const ICON_MORE_HORIZONTAL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M18 14a2 2 0 1 1 0-4a2 2 0 0 1 0 4M6 14a2 2 0 1 1 0-4a2 2 0 0 1 0 4m6 0a2 2 0 1 1 0-4a2 2 0 0 1 0 4" />
</svg>"#;

pub const ICON_FOLDER_ADD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M13 20H8c-2.828 0-4.243 0-5.121-.879C2 18.243 2 16.828 2 14V8.492c0-2.338 0-3.507.616-4.313a3 3 0 0 1 .563-.563C3.985 3 5.154 3 7.492 3c.674 0 1.012 0 1.322.104q.125.043.245.101c.293.145.533.382 1.012.857l.777.772c.577.573.866.859 1.232 1.01c.366.15.772.15 1.586.15H16c2.828 0 4.243 0 5.121.88c.879.878.879 2.292.879 5.12v.506M19 15v6m3-3h-6" />
</svg>"#;

pub const ICON_RENAME: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M3.782 16.31L3 21l4.69-.782a3.96 3.96 0 0 0 2.151-1.106L20.42 8.532a1.98 1.98 0 0 0 0-2.8L18.269 3.58a1.98 1.98 0 0 0-2.802 0L4.888 14.16a3.96 3.96 0 0 0-1.106 2.15M14 6l4 4" />
</svg>"#;

pub const ICON_TRASH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M18.852 16.374L19.5 6h-15l.648 10.374c.167 2.666.25 3.999 1.116 4.813S8.466 22 11.137 22h1.726c2.671 0 4.007 0 4.873-.814c.866-.813.949-2.146 1.116-4.812M16 6h5m-5 0l-.622-1.66c-.377-1.005-.566-1.508-.938-1.837a2 2 0 0 0-.39-.27C13.61 2 13.074 2 12 2s-1.61 0-2.05.233a2 2 0 0 0-.39.27c-.372.33-.56.832-.938 1.838L8 6m8 0H8M3 6h5m1.5 5v6m5-6v6" />
</svg>"#;

pub const ICON_MINIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7" d="M6 12h12" />
</svg>"#;

pub const ICON_COPY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M7 11V9c0-3.3 0-4.95 1.025-5.975S10.7 2 14 2s4.95 0 5.975 1.025S21 5.7 21 9v2c0 3.3 0 4.95-1.025 5.975S17.3 18 14 18s-4.95 0-5.975-1.025S7 14.3 7 11" />
		<path d="M3 6v9c0 3.3 0 4.95 1.025 5.975S6.7 22 10 22h7" />
	</g>
</svg>"#;

pub const ICON_COPY_CHEVRON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M18 9s-4.419 6-6 6s-6-6-6-6" />
</svg>"#;

pub const ICON_STAR_FILLED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M10.788 3.21c.448-1.077 1.976-1.077 2.424 0l2.082 5.006l5.404.434c1.164.093 1.636 1.545.749 2.305l-4.117 3.527l1.257 5.273c.271 1.136-.964 2.033-1.96 1.425L12 18.354L7.373 21.18c-.996.608-2.231-.29-1.96-1.425l1.257-5.273l-4.117-3.527c-.887-.76-.415-2.212.749-2.305l5.404-.434z" clip-rule="evenodd" />
</svg>"#;

pub const ICON_STAR_OUTLINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M11.48 3.499a.562.562 0 0 1 1.04 0l2.125 5.111a.56.56 0 0 0 .475.345l5.518.442c.499.04.701.663.321.988l-4.204 3.602a.56.56 0 0 0-.182.557l1.285 5.385a.562.562 0 0 1-.84.61l-4.725-2.885a.56.56 0 0 0-.586 0L6.982 20.54a.562.562 0 0 1-.84-.61l1.285-5.386a.56.56 0 0 0-.182-.557l-4.204-3.602a.562.562 0 0 1 .321-.988l5.518-.442a.56.56 0 0 0 .475-.345z" />
</svg>"#;

pub const ICON_SEARCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7">
		<circle cx="11" cy="11" r="6.5" />
		<path d="M16 16l4 4" />
	</g>
</svg>"#;

pub const ICON_CALENDAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<rect x="4" y="5.5" width="16" height="14.5" rx="2.2" />
		<path d="M8 3.5v3M16 3.5v3M4 10h16" />
	</g>
</svg>"#;

pub const ICON_USERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7">
		<circle cx="9.5" cy="8.5" r="3" />
		<path d="M4 19a5.5 5.5 0 0 1 11 0M16 7.5a2.5 2.5 0 0 1 0 5M17.5 14.5A4.5 4.5 0 0 1 21 19" />
	</g>
</svg>"#;

pub const ICON_LINES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 14 14">
	<path d="M0 0h14v14H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M7 .5C5.59.5 4.214.544 2.885.627A2.41 2.41 0 0 0 .627 2.885A66 66 0 0 0 .5 7c0 1.41.044 2.786.127 4.115a2.41 2.41 0 0 0 2.258 2.258q1.602.1 3.285.122c.282.003.501-.238.607-.499q.06-.147.158-.278c.72-.96 1.198-1.882 1.413-3.322c.16-1.068 1.063-1.99 2.268-1.99h2.68c.11 0 .201-.09.202-.2l.002-.202V7c0-1.41-.044-2.786-.127-4.115A2.41 2.41 0 0 0 11.115.627A66 66 0 0 0 7 .5m1.27 12.498c-.122.182.02.425.235.38c2.005-.412 4.361-1.918 4.891-4.51a.178.178 0 0 0-.177-.212h-2.603c-.525 0-.954.406-1.032.925c-.143.955-.39 1.727-.729 2.416a8 8 0 0 1-.584 1.001" clip-rule="evenodd" />
</svg>"#;

pub const ICON_WAVEFORM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="2" d="M4.5 10v4M8.2 7v10M12 4.5v15M15.8 7.5v9M19.5 10.5v3" />
</svg>"#;

pub const ICON_PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M3 3.732a1.5 1.5 0 0 1 2.305-1.265l6.706 4.267a1.5 1.5 0 0 1 0 2.531l-6.706 4.268A1.5 1.5 0 0 1 3 12.267z" />
</svg>"#;

pub const ICON_STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<rect width="10" height="10" x="3" y="3" fill="currentColor" rx="1.5" />
</svg>"#;

pub const ICON_TRANSCRIPT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M5.99 13.93c.42 0 .83-.07 1.22-.17c-.09.3-.17.61-.32.88c-.11.31-.29.58-.47.84c-.15.29-.41.49-.6.74c-.2.24-.47.4-.69.6c-.21.21-.49.32-.71.46c-.23.13-.43.28-.65.35c-.21.09-.39.16-.54.22c-.3.12-.47.2-.47.2l.48 1.94s.22-.05.6-.14c.19-.05.42-.1.69-.17c.27-.05.56-.19.88-.31c.32-.14.69-.24 1.03-.47c.34-.22.74-.4 1.09-.69c.34-.3.75-.56 1.05-.94c.33-.36.66-.73.91-1.16c.29-.41.49-.86.7-1.3c.19-.44.34-.9.47-1.34c.24-.88.34-1.72.38-2.44c.03-.72.01-1.32-.03-1.75c-.02-.2-.04-.4-.06-.54l-.03-.17c-.2-2.56-2.31-4.58-4.93-4.58c-2.74 0-4.96 2.22-4.96 4.96s2.22 4.96 4.96 4.96Zm11.97 0c.42 0 .83-.07 1.22-.17c-.09.3-.17.61-.32.88c-.11.31-.29.58-.47.84c-.15.29-.41.49-.6.74c-.2.24-.47.4-.69.6c-.21.21-.49.32-.71.46c-.23.13-.43.28-.65.35c-.21.09-.39.16-.54.22c-.3.12-.47.2-.47.2l.48 1.94s.22-.05.6-.14c.19-.05.42-.1.69-.17c.27-.05.56-.19.88-.31c.32-.14.69-.24 1.03-.47c.34-.22.74-.4 1.09-.69c.34-.3.75-.56 1.05-.94c.33-.36.66-.73.91-1.16c.29-.41.49-.86.7-1.3c.19-.44.34-.9.47-1.34c.24-.88.34-1.72.38-2.44c.03-.72.01-1.32-.03-1.75c-.02-.2-.04-.4-.06-.54l-.03-.17c-.2-2.56-2.31-4.58-4.93-4.58c-2.74 0-4.96 2.22-4.96 4.96s2.22 4.96 4.96 4.96Z" />
</svg>"#;

pub const ICON_SLIDERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7" d="M7 4v16M17 4v16M4.5 9h5M14.5 15h5" />
</svg>"#;

pub const ICON_CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.6" d="M5.5 12.5l4.2 4.2L18.5 7.5" />
</svg>"#;

pub const ICON_COPY_CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 56 56">
	<path d="M0 0h56v56H0z" fill="none" />
	<path fill="currentColor" d="m45.646 14.646l.708.708a2 2 0 0 1 0 2.828l-22.94 22.94a2 2 0 0 1-2.828 0l-9.94-9.94a2 2 0 0 1 0-2.828l.708-.708a2 2 0 0 1 2.828 0l6.404 6.404a2 2 0 0 0 2.828 0l19.404-19.404a2 2 0 0 1 2.828 0" />
</svg>"#;

pub const ICON_CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M18 9s-4.419 6-6 6s-6-6-6-6" />
</svg>"#;

pub const ICON_REGENERATE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M21 12a9 9 0 1 1-1.383-4.797m1.09-4.202l-.173 2.054c-.124 1.479-.186 2.218-.668 2.634s-1.193.343-2.615.197l-2.044-.21" />
</svg>"#;

pub const ICON_SLASH_HEADING: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m14 21l4-18M6 21l4-18M5 8h16M3 16h16" />
</svg>"#;

pub const ICON_SLASH_BULLET: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M9.75 5.5h10.5M9.75 12h10.5m-10.5 6.5h10.5" />
		<circle cx="5" cy="5.5" r="1.5" />
		<circle cx="5" cy="12" r="1.5" />
		<circle cx="5" cy="18.5" r="1.5" />
	</g>
</svg>"#;

pub const ICON_SLASH_CHECKLIST: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-width="1.5">
		<path stroke-linecap="round" d="M12.996 6h8m-8 6h8m-8 6h8" />
		<path stroke-linejoin="round" d="M4.23 19.348c.368.152.834.152 1.766.152s1.398 0 1.765-.152a2 2 0 0 0 1.083-1.083c.152-.367.152-.833.152-1.765s0-1.398-.152-1.765a2 2 0 0 0-1.083-1.083c-.367-.152-.833-.152-1.765-.152s-1.398 0-1.765.152a2 2 0 0 0-1.083 1.083c-.152.367-.152.833-.152 1.765s0 1.398.152 1.765a2 2 0 0 0 1.083 1.083Z" />
		<path stroke-linecap="round" stroke-linejoin="round" d="M2.996 7.167s.75 0 1.5 1.333c0 0 2.382-3.333 4.5-4" />
	</g>
</svg>"#;

pub const ICON_MODEL_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M13.666 6.494H16c2.828 0 4.243 0 5.121.88c.879.878.879 2.292.879 5.12V14.5c0 2.828 0 4.243-.879 5.121c-.878.879-2.293.879-5.121.879H8c-2.828 0-4.243 0-5.121-.879C2 18.743 2 17.328 2 14.5V8.992c0-2.338 0-3.507.616-4.313a3 3 0 0 1 .563-.563C3.985 3.5 5.154 3.5 7.492 3.5c.674 0 1.012 0 1.322.104q.125.043.245.101c.293.145.533.382 1.012.857l.777.772c.577.573.866.859 1.232 1.01c.366.15.772.15 1.586.15" />
		<path d="M12 11.625V13.5m0 0v1.875m0-1.875h-1.5m1.5 0h1.5m1.5 0l-1.301-.434a2 2 0 0 1-1.265-1.265L12 10.5l-.434 1.301a2 2 0 0 1-1.265 1.265L9 13.5l1.301.434a2 2 0 0 1 1.265 1.265L12 16.5l.434-1.301a2 2 0 0 1 1.265-1.265z" />
	</g>
</svg>"#;

pub const ICON_ENHANCE_STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9.853 4.865L8.758 8.697a3 3 0 0 1-2.06 2.06l-3.833 1.096a1.193 1.193 0 0 0 0 2.294l3.832 1.095a3 3 0 0 1 2.06 2.06l1.096 3.833a1.193 1.193 0 0 0 2.294 0l1.095-3.833a3 3 0 0 1 2.06-2.06l3.833-1.095a1.193 1.193 0 0 0 0-2.294l-3.832-1.095a3 3 0 0 1-2.06-2.06l-1.096-3.833a1.193 1.193 0 0 0-2.294 0M19.5 2.938V4.5m0 0v1.563m0-1.563h-1.25m1.25 0h1.25m1.25 0l-1.084-.361a1.67 1.67 0 0 1-1.055-1.055L19.5 2l-.361 1.084a1.67 1.67 0 0 1-1.055 1.055L17 4.5l1.084.361c.498.166.889.557 1.055 1.055L19.5 7l.361-1.084a1.67 1.67 0 0 1 1.055-1.055z" />
</svg>"#;

pub use crate::filled_icons::{FILLED_ICONS, filled_icon_by_name as icon_by_name};

/// Curated 24 solid filled icons dedicated to Speaker profiles (3 rows of 8 in the Edit Speaker modal).
pub const SPEAKER_ICONS: &[(&str, &[u8])] = &[
    (
        "user",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M8 8a3 3 0 1 0 0-6a3 3 0 0 0 0 6m4.735 6c.618 0 1.093-.561.872-1.139a6.002 6.002 0 0 0-11.215 0c-.22.578.254 1.139.872 1.139z" />
</svg>"#,
    ),
    (
        "megaphone",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M13.407 2.59a.75.75 0 0 0-1.464.326c.365 1.636.557 3.337.557 5.084s-.192 3.448-.557 5.084a.75.75 0 0 0 1.464.327c.264-1.185.444-2.402.531-3.644a2 2 0 0 0 0-3.534a25 25 0 0 0-.531-3.643M4.348 11H4a3 3 0 0 1 0-6h2c1.647 0 3.217-.332 4.646-.933C10.878 5.341 11 6.655 11 8s-.122 2.659-.354 3.933a12 12 0 0 0-4.23-.925c.203.718.478 1.407.816 2.057c.12.23.057.515-.155.663l-.828.58a.484.484 0 0 1-.707-.16A13 13 0 0 1 4.348 11" />
</svg>"#,
    ),
    (
        "briefcase",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<g fill="currentColor">
		<path fill-rule="evenodd" d="M6 3.75A2.75 2.75 0 0 1 8.75 1h2.5A2.75 2.75 0 0 1 14 3.75v.443q.857.083 1.706.2C17.053 4.582 18 5.75 18 7.07v3.469c0 1.126-.694 2.191-1.83 2.54c-1.952.599-4.024.921-6.17.921s-4.219-.322-6.17-.921C2.694 12.73 2 11.665 2 10.539V7.07c0-1.321.947-2.489 2.294-2.676A41 41 0 0 1 6 4.193zm6.5 0v.325a42 42 0 0 0-5 0V3.75c0-.69.56-1.25 1.25-1.25h2.5c.69 0 1.25.56 1.25 1.25M10 10a1 1 0 0 0-1 1v.01a1 1 0 0 0 1 1h.01a1 1 0 0 0 1-1V11a1 1 0 0 0-1-1z" clip-rule="evenodd" />
		<path d="M3 15.055v-.684q.188.08.39.142c2.092.642 4.313.987 6.61.987s4.518-.345 6.61-.987q.202-.062.39-.142v.684c0 1.347-.985 2.53-2.363 2.686a41.5 41.5 0 0 1-9.274 0C3.985 17.585 3 16.402 3 15.055" />
	</g>
</svg>"#,
    ),
    (
        "smiley",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M10 18a8 8 0 1 0 0-16a8 8 0 0 0 0 16m3.536-4.464a.75.75 0 1 0-1.061-1.061a3.5 3.5 0 0 1-4.95 0a.75.75 0 0 0-1.06 1.06a5 5 0 0 0 7.07 0M9 8.5c0 .828-.448 1.5-1 1.5s-1-.672-1-1.5S7.448 7 8 7s1 .672 1 1.5m3 1.5c.552 0 1-.672 1-1.5S12.552 7 12 7s-1 .672-1 1.5s.448 1.5 1 1.5" clip-rule="evenodd" />
</svg>"#,
    ),
    (
        "glasses",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="m21.98 14.78l-1.65-7.43A2.99 2.99 0 0 0 17.4 5H16v2h1.4c.47 0 .87.32.98.78l.79 3.54a4.4 4.4 0 0 0-1.66-.33c-1.95 0-3.6 1.26-4.22 3h-2.55c-.62-1.74-2.27-3-4.22-3c-.59 0-1.14.12-1.66.33l.79-3.54c.1-.46.5-.78.98-.78h1.4V5h-1.4c-1.42 0-2.62.97-2.93 2.35l-1.65 7.43h.05c-.04.24-.07.47-.07.72c0 2.48 2.02 4.5 4.5 4.5c2.31 0 4.2-1.76 4.45-4h2.1c.25 2.24 2.14 4 4.45 4c2.48 0 4.5-2.02 4.5-4.5c0-.24-.03-.47-.07-.71h.05ZM6.5 18a2.5 2.5 0 0 1 0-5a2.5 2.5 0 0 1 0 5m11 0a2.5 2.5 0 0 1 0-5a2.5 2.5 0 0 1 0 5" />
</svg>"#,
    ),
    (
        "robot",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M13 2c0-.552-.448-1-1-1-.552 0-1 .448-1 1v4H9.8c-1.668 0-2.748 0-3.654.294c-1.826.594-3.258 2.026-3.852 3.852C1.999 11.052 2 12.13 2 13.8v.4c0 1.669 0 2.748.294 3.654c.594 1.826 2.026 3.258 3.852 3.852c.906.295 1.985.294 3.654.294h4.4c1.669 0 2.748 0 3.654-.294c1.826-.594 3.258-2.026 3.852-3.852c.295-.906.294-1.985.294-3.654v-.4c0-1.669 0-2.748-.294-3.654c-.594-1.826-2.026-3.258-3.852-3.852C16.948 5.999 15.87 6 14.2 6H13zM6.9 13c0-1.16.94-2.1 2.1-2.1 1.16 0 2.1.94 2.1 2.1c0 1.16-.94 2.1-2.1 2.1-1.16 0-2.1-.94-2.1-2.1Zm6 0c0-1.16.94-2.1 2.1-2.1 1.16 0 2.1.94 2.1 2.1c0 1.16-.94 2.1-2.1 2.1-1.16 0-2.1-.94-2.1-2.1Z" clip-rule="evenodd" />
</svg>"#,
    ),
    (
        "crown",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="currentColor">
		<path fill-rule="evenodd" d="M4.32 6.36L7.13 8.56A0.61 0.61 0 0 0 8.03 8.4L10.46 4.43A1.81 1.81 0 0 1 13.54 4.43L15.97 8.4A0.61 0.61 0 0 0 16.87 8.56L19.68 6.36A1.27 1.27 0 0 1 21.7 7.62L20.14 14.99A3.07 3.07 0 0 1 17.13 17.42L6.87 17.42A3.07 3.07 0 0 1 3.86 14.99L2.3 7.62A1.27 1.27 0 0 1 4.32 6.36Z M12.21 11.45L12.4 11.51L12.58 11.61L12.73 11.73L12.85 11.89L12.94 12.07L13 12.26L13.01 12.46L12.98 12.66L12.92 12.85L12.82 13.02L12.69 13.17L12.53 13.29L12.34 13.37L12.15 13.42L12.01 13.43L12 13.43L11.8 13.41L11.61 13.35L11.44 13.26L11.28 13.13L11.16 12.97L11.07 12.79L11.01 12.6L11 12.4L11.03 12.2L11.09 12.01L11.19 11.84L11.33 11.69L11.49 11.57L11.67 11.49L11.86 11.44L12 11.43L12.01 11.43Z" />
		<path d="M5.09 19.45 L18.91 19.45 A0.97 0.97 0 0 1 18.91 21.4 L5.09 21.4 A0.97 0.97 0 0 1 5.09 19.45 Z" />
	</g>
</svg>"#,
    ),
    (
        "hardhat",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 640 640">
	<path d="M0 0h640v640H0z" fill="none" />
	<path fill="currentColor" d="M384 328V128c0-17.7-14.3-32-32-32h-64c-17.7 0-32 14.3-32 32v200c0 13.3-10.7 24-24 24s-24-10.7-24-24V142.1C122 173.8 64 255.8 64 352v64h512v-64c-1-95.2-58.4-177.7-144-209.8V328c0 13.3-10.7 24-24 24s-24-10.7-24-24M72 464c-22.1 0-40 17.9-40 40s17.9 40 40 40h496c22.1 0 40-17.9 40-40s-17.9-40-40-40z" />
</svg>"#,
    ),
    (
        "skull",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 48 48">
	<path d="M0 0h48v48H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M24 1.5C12.278 1.5 2.5 10.086 2.5 21c0 9.203 6.973 16.767 16.17 18.896q.042.723.085 1.298c.176 2.317 1.723 4.292 4.166 4.705c.546.093 1.18.183 1.915.264a1.5 1.5 0 0 0 1.664-1.491V42a1.5 1.5 0 0 1 3 0v2.995a1.5 1.5 0 0 0 1.484 1.5a93 93 0 0 0 3.05-.017a1.5 1.5 0 0 0 1.466-1.5V42a1.5 1.5 0 0 1 3 0v2.548a1.5 1.5 0 0 0 1.707 1.485q.469-.065.872-.134c2.443-.413 3.99-2.387 4.165-4.705c.134-1.766.256-4.517.256-8.694V20q-.001-.21-.055-.403C44.644 9.354 35.218 1.5 24 1.5M42.5 23c0-2.753-1.811-4.5-3.5-4.5s-3.5 1.747-3.5 4.5s1.812 4.5 3.5 4.5s3.5-1.747 3.5-4.5m-21 0c0-2.61 1.911-4.5 4-4.5s4 1.89 4 4.5s-1.911 4.5-4 4.5s-4-1.89-4-4.5" clip-rule="evenodd" />
</svg>"#,
    ),
    (
        "music",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none">
		<path fill="currentColor" d="M10 21H9a2 2 0 0 1-2-2v-1a2 2 0 0 1 2-2h3V4l5-1v4l-5 1v11a2 2 0 0 1-2 2" />
		<path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 16v3a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2v-1a2 2 0 0 1 2-2zm0 0V8m0 0V4l5-1v4z" />
	</g>
</svg>"#,
    ),
    (
        "heart",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<path fill="currentColor" d="m9.653 16.915l-.005-.003l-.019-.01l-.067-.035l-.243-.135a22 22 0 0 1-3.434-2.412C4.045 12.733 2 10.352 2 7.5a4.5 4.5 0 0 1 8-2.828A4.5 4.5 0 0 1 18 7.5c0 2.852-2.044 5.233-3.885 6.82a22 22 0 0 1-3.744 2.582l-.019.01l-.005.003h-.002a.74.74 0 0 1-.69.001z" />
</svg>"#,
    ),
    (
        "headphones",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M4.362 11.717c-.304.087-.595.216-.864.384c.22-4.535 3.961-8.1 8.502-8.1 4.541 0 8.282 3.565 8.502 8.1c-.9-.563-2.012-.671-3.003-.291-.991.38-1.746 1.203-2.039 2.223l-1.05 3.657c-.514 1.794.523 3.664 2.316 4.179 1.794.514 3.665-.523 4.179-2.317l1.042-3.633c.375-1.097.565-2.248.564-3.407C22.512 6.706 17.806 2 12 2S1.488 6.706 1.488 12.512c0 1.19.198 2.337.564 3.406l1.042 3.634c.514 1.794 2.385 2.831 4.179 2.317 1.794-.514 2.831-2.385 2.317-4.179l-1.05-3.657c-.515-1.792-2.384-2.828-4.177-2.316Z" />
</svg>"#,
    ),
    (
        "sparkle",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M13.29 3.78L14.64 7.43A3.28 3.28 0 0 0 16.57 9.36L20.22 10.71A1.37 1.37 0 0 1 20.22 13.29L16.57 14.64A3.28 3.28 0 0 0 14.64 16.57L13.29 20.22A1.37 1.37 0 0 1 10.71 20.22L9.36 16.57A3.28 3.28 0 0 0 7.43 14.64L3.78 13.29A1.37 1.37 0 0 1 3.78 10.71L7.43 9.36A3.28 3.28 0 0 0 9.36 7.43L10.71 3.78A1.37 1.37 0 0 1 13.29 3.78Z" />
</svg>"#,
    ),
    (
        "flame",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M12.063 2.065a.67.67 0 0 0-.759.149a.8.8 0 0 0-.205.738c.099.44.151.9.151 1.37c0 1.076-.271 1.83-.738 2.455c-.474.635-1.16 1.152-2.027 1.735a.3.3 0 0 0-.038.031l-.105.106a6.75 6.75 0 1 0 9.685 2.63a.25.25 0 0 0-.413-.05l-.208.241c-.878 1.026-1.587 1.855-3.04 2.225c-.062.015-.1.004-.127-.013a.24.24 0 0 1-.091-.124a.41.41 0 0 1 .074-.414c.777-.843 1.329-1.987 1.526-3.614c.37-3.048-1.015-6.294-3.685-7.465" />
</svg>"#,
    ),
    (
        "mic",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M18.06 9.83L18.24 9.88L18.41 9.96L18.56 10.08L18.67 10.22L18.76 10.39L18.81 10.57L18.82 10.7L18.82 10.92L18.81 10.96L18.79 11.48L18.79 11.55L18.72 12.06L18.7 12.14L18.59 12.65L18.57 12.72L18.42 13.22L18.39 13.29L18.19 13.77L18.16 13.83L17.92 14.29L17.88 14.36L17.6 14.8L17.56 14.86L17.24 15.27L17.2 15.33L16.85 15.71L16.79 15.77L16.41 16.11L16.35 16.16L15.94 16.48L15.88 16.52L15.44 16.8L15.37 16.84L14.91 17.08L14.85 17.11L14.37 17.31L14.3 17.34L13.8 17.49L13.73 17.51L13.22 17.62L13.14 17.64L12.88 17.67L12.88 19.77L16 19.77L16.19 19.79L16.36 19.84L16.52 19.94L16.66 20.07L16.77 20.22L16.84 20.39L16.87 20.58L16.87 20.76L16.82 20.94L16.74 21.11L16.62 21.26L16.48 21.37L16.31 21.46L16.13 21.51L16 21.52L8 21.52L7.81 21.5L7.64 21.44L7.48 21.34L7.34 21.21L7.23 21.06L7.16 20.89L7.13 20.7L7.13 20.52L7.18 20.34L7.26 20.17L7.38 20.02L7.52 19.91L7.69 19.82L7.87 19.77L8 19.77L11.13 19.77L11.13 17.67L10.86 17.64L10.78 17.62L10.27 17.51L10.2 17.49L9.71 17.34L9.63 17.31L9.15 17.11L9.09 17.08L8.63 16.84L8.56 16.8L8.12 16.52L8.06 16.48L7.65 16.16L7.59 16.11L7.21 15.77L7.16 15.71L6.81 15.33L6.76 15.27L6.44 14.86L6.4 14.8L6.12 14.36L6.08 14.29L5.84 13.83L5.81 13.77L5.61 13.29L5.58 13.22L5.43 12.72L5.41 12.65L5.3 12.14L5.28 12.06L5.22 11.55L5.21 11.48L5.19 10.96L5.19 10.92L5.19 10.7L5.21 10.51L5.26 10.34L5.36 10.18L5.49 10.04L5.64 9.93L5.81 9.86L6 9.83L6.18 9.83L6.36 9.88L6.53 9.96L6.68 10.08L6.79 10.22L6.88 10.39L6.93 10.57L6.94 10.7L6.94 10.9L6.96 11.36L7.01 11.81L7.11 12.22L7.24 12.66L7.41 13.07L7.61 13.45L7.68 13.56L7.71 13.61L7.86 13.84L7.95 13.96L8.11 14.18L8.22 14.31L8.41 14.51L8.52 14.62L8.72 14.81L8.85 14.92L9.07 15.08L9.2 15.17L9.43 15.32L9.57 15.4L9.81 15.53L9.96 15.6L10.21 15.7L10.37 15.76L10.63 15.84L10.78 15.88L11.05 15.94L11.21 15.97L11.48 16.01L11.65 16.02L11.92 16.03L12.08 16.03L12.36 16.02L12.52 16.01L12.79 15.97L12.95 15.94L13.22 15.88L13.37 15.84L13.63 15.76L13.79 15.7L14.04 15.6L14.19 15.53L14.43 15.4L14.58 15.32L14.81 15.17L14.93 15.08L15.15 14.92L15.28 14.81L15.48 14.62L15.59 14.51L15.78 14.31L15.89 14.18L16.05 13.96L16.14 13.84L16.29 13.61L16.32 13.56L16.39 13.45L16.59 13.07L16.76 12.66L16.89 12.22L16.99 11.81L17.05 11.36L17.07 10.9L17.07 10.7L17.09 10.51L17.14 10.34L17.24 10.18L17.37 10.04L17.52 9.93L17.69 9.86L17.88 9.83ZM12.3 1.2L12.37 1.2L12.62 1.24L12.7 1.25L12.95 1.3L13.02 1.32L13.27 1.39L13.34 1.42L13.58 1.51L13.65 1.54L13.88 1.65L13.94 1.69L14.16 1.82L14.22 1.86L14.44 2.01L14.49 2.06L14.69 2.22L14.74 2.27L14.93 2.46L14.97 2.51L15.14 2.71L15.19 2.77L15.34 2.98L15.38 3.04L15.51 3.26L15.54 3.32L15.66 3.56L15.69 3.62L15.78 3.86L15.8 3.94L15.88 4.18L15.89 4.25L15.95 4.51L15.96 4.58L15.99 4.84L15.99 4.91L16 5.17L16.01 5.2L16.01 11.03L16 11.07L15.99 11.34L15.99 11.42L15.95 11.69L15.94 11.76L15.88 12.03L15.86 12.1L15.78 12.36L15.75 12.44L15.65 12.69L15.61 12.76L15.49 13L15.45 13.07L15.3 13.3L15.26 13.36L15.09 13.57L15.04 13.64L14.86 13.84L14.81 13.89L14.61 14.07L14.54 14.12L14.33 14.29L14.27 14.33L14.04 14.48L13.97 14.52L13.73 14.64L13.66 14.68L13.41 14.78L13.33 14.81L13.07 14.89L13 14.91L12.73 14.97L12.66 14.98L12.39 15.02L12.31 15.02L12.04 15.03L11.96 15.03L11.69 15.02L11.61 15.02L11.34 14.98L11.27 14.97L11 14.91L10.93 14.89L10.67 14.81L10.6 14.78L10.34 14.68L10.27 14.64L10.03 14.52L9.96 14.48L9.73 14.33L9.67 14.29L9.46 14.12L9.4 14.07L9.19 13.89L9.14 13.84L8.96 13.64L8.91 13.57L8.74 13.36L8.7 13.3L8.55 13.07L8.51 13L8.39 12.76L8.35 12.69L8.25 12.44L8.22 12.36L8.14 12.1L8.12 12.03L8.06 11.76L8.05 11.69L8.02 11.42L8.01 11.34L8 11.07L8 11.03L8 5.2L8 5.17L8.01 4.91L8.01 4.84L8.04 4.58L8.05 4.51L8.11 4.25L8.12 4.18L8.2 3.94L8.22 3.86L8.32 3.62L8.34 3.56L8.46 3.32L8.49 3.26L8.62 3.04L8.66 2.98L8.81 2.77L8.86 2.71L9.03 2.51L9.07 2.46L9.26 2.27L9.31 2.22L9.51 2.06L9.57 2.01L9.78 1.86L9.84 1.82L10.06 1.69L10.12 1.65L10.35 1.54L10.42 1.51L10.66 1.42L10.73 1.39L10.98 1.32L11.05 1.3L11.31 1.25L11.38 1.24L11.63 1.2L11.7 1.2L11.96 1.19L12.04 1.19Z" />
</svg>"#,
    ),
    (
        "tie",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 14 14">
	<path d="M0 0h14v14H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M5.5 3.104h3l.561-1.684A1 1 0 0 0 8.113.104H5.887A1 1 0 0 0 4.94 1.42zm3.967 8.255L8.5 4.104h-3l-.967 7.255a.5.5 0 0 0 .142.42l1.971 1.971a.5.5 0 0 0 .708 0l1.971-1.972a.5.5 0 0 0 .142-.42" clip-rule="evenodd" />
</svg>"#,
    ),
    (
        "mask",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M4.02 3.03L4.17 3.07L4.58 3.2L5.05 3.32L5.54 3.43L6.15 3.53L6.76 3.62L7.43 3.7L8.13 3.77L8.87 3.82L9.65 3.86L9.65 3.86L10.41 3.89L11.21 3.91L12 3.92L12.79 3.91L13.59 3.89L14.36 3.86L14.36 3.86L15.13 3.82L15.87 3.77L16.57 3.7L17.24 3.62L17.85 3.53L18.46 3.43L18.95 3.32L19.42 3.2L19.83 3.07L20.01 3.03L20.2 3.03L20.38 3.07L20.55 3.15L20.7 3.26L20.82 3.4L20.91 3.57L20.96 3.75L20.98 3.9L20.98 10.94L20.96 11.61L20.96 11.66L20.91 12.31L20.9 12.35L20.82 12.99L20.81 13.04L20.7 13.66L20.69 13.71L20.54 14.31L20.53 14.36L20.36 14.94L20.34 14.99L20.14 15.56L20.12 15.61L19.89 16.15L19.86 16.2L19.6 16.73L19.58 16.77L19.29 17.28L19.26 17.32L18.95 17.81L18.92 17.85L18.58 18.31L18.54 18.35L18.18 18.79L18.14 18.83L17.75 19.24L17.71 19.28L17.3 19.67L17.25 19.7L16.81 20.06L16.77 20.09L16.31 20.42L16.26 20.45L15.78 20.76L15.73 20.79L15.23 21.06L15.18 21.08L14.66 21.33L14.6 21.35L14.06 21.56L14.01 21.58L13.45 21.76L13.39 21.77L12.81 21.92L12.76 21.93L12.16 22.04L11.98 22.06L11.84 22.04L11.24 21.93L11.19 21.92L10.61 21.77L10.55 21.76L9.99 21.58L9.94 21.56L9.4 21.35L9.35 21.33L8.82 21.08L8.77 21.06L8.27 20.79L8.22 20.76L7.74 20.45L7.69 20.42L7.23 20.09L7.19 20.06L6.75 19.7L6.71 19.67L6.29 19.28L6.25 19.24L5.86 18.83L5.82 18.79L5.46 18.35L5.43 18.31L5.08 17.85L5.05 17.81L4.74 17.32L4.71 17.28L4.42 16.77L4.4 16.73L4.14 16.2L4.12 16.15L3.88 15.61L3.86 15.56L3.66 14.99L3.64 14.94L3.47 14.36L3.46 14.31L3.31 13.71L3.3 13.66L3.19 13.04L3.18 12.99L3.1 12.35L3.1 12.31L3.05 11.66L3.04 11.61L3.03 10.94L3.03 3.9L3.05 3.71L3.1 3.54L3.2 3.38L3.33 3.24L3.48 3.13L3.65 3.06L3.84 3.03ZM15.22 13.41L15.03 13.48L14.86 13.58L14.71 13.71L14.35 14.12L14.01 14.45L13.69 14.73L13.38 14.96L13.07 15.14L12.78 15.27L12.52 15.36L12.26 15.41L12 15.43L11.75 15.41L11.48 15.36L11.22 15.27L10.93 15.14L10.62 14.96L10.31 14.73L9.99 14.45L9.65 14.12L9.29 13.71L9.19 13.62L9.02 13.5L8.84 13.43L8.64 13.39L8.44 13.39L8.25 13.42L8.06 13.5L7.9 13.62L7.76 13.76L7.65 13.93L7.58 14.11L7.54 14.31L7.55 14.51L7.59 14.7L7.68 14.89L7.79 15.05L8.18 15.48L8.22 15.52L8.61 15.9L8.66 15.95L9.04 16.28L9.11 16.33L9.49 16.61L9.57 16.66L9.95 16.89L10.04 16.93L10.43 17.11L10.53 17.15L10.92 17.28L11.04 17.31L11.42 17.39L11.55 17.4L11.94 17.43L12.07 17.43L12.45 17.4L12.58 17.39L12.96 17.31L13.08 17.28L13.47 17.15L13.57 17.11L13.96 16.93L14.05 16.89L14.43 16.66L14.51 16.61L14.89 16.33L14.96 16.28L15.34 15.95L15.39 15.9L15.78 15.52L15.82 15.48L16.21 15.05L16.29 14.94L16.39 14.76L16.44 14.57L16.46 14.37L16.44 14.17L16.38 13.98L16.28 13.81L16.15 13.65L15.99 13.53L15.81 13.44L15.62 13.39L15.42 13.38ZM8.84 8.3L8.71 8.32L8.56 8.34L8.43 8.37L8.28 8.42L8.15 8.48L8.04 8.54L7.91 8.61L7.82 8.67L7.69 8.77L7.61 8.83L7.49 8.95L7.43 9.01L7.3 9.15L7.25 9.2L7.13 9.36L7.1 9.41L6.97 9.59L6.9 9.71L6.83 9.89L6.79 10.09L6.8 10.29L6.84 10.48L6.93 10.67L7.05 10.83L7.19 10.96L7.36 11.07L7.55 11.13L7.75 11.16L7.95 11.15L8.14 11.1L8.32 11.01L8.48 10.89L8.61 10.73L8.71 10.59L8.81 10.46L8.87 10.39L8.92 10.34L8.97 10.39L9.04 10.46L9.13 10.58L9.24 10.74L9.33 10.85L9.48 10.98L9.66 11.08L9.85 11.14L10.04 11.16L10.24 11.14L10.44 11.09L10.61 10.99L10.77 10.87L10.89 10.71L10.99 10.54L11.04 10.35L11.06 10.15L11.04 9.95L10.98 9.76L10.88 9.58L10.75 9.4L10.72 9.36L10.59 9.2L10.54 9.14L10.42 9.01L10.36 8.95L10.23 8.83L10.15 8.76L10.03 8.67L9.93 8.61L9.81 8.53L9.7 8.48L9.57 8.42L9.41 8.37L9.29 8.34L9.14 8.32L9.01 8.3ZM14.99 8.3L14.87 8.32L14.71 8.34L14.59 8.37L14.43 8.42L14.31 8.48L14.19 8.53L14.07 8.61L13.97 8.67L13.85 8.76L13.77 8.83L13.64 8.95L13.58 9.01L13.46 9.14L13.41 9.2L13.28 9.36L13.25 9.4L13.12 9.58L13.05 9.7L12.98 9.89L12.94 10.09L12.95 10.29L12.99 10.48L13.08 10.66L13.19 10.82L13.34 10.96L13.51 11.06L13.7 11.13L13.9 11.16L14.1 11.15L14.29 11.1L14.47 11.01L14.63 10.89L14.76 10.74L14.87 10.58L14.96 10.46L15.03 10.39L15.08 10.34L15.13 10.39L15.19 10.46L15.29 10.59L15.39 10.73L15.48 10.84L15.63 10.97L15.8 11.07L15.99 11.14L16.19 11.16L16.39 11.14L16.58 11.09L16.76 11L16.91 10.87L17.04 10.72L17.14 10.54L17.19 10.35L17.21 10.15L17.19 9.95L17.13 9.76L17.03 9.59L16.9 9.41L16.87 9.36L16.75 9.2L16.7 9.15L16.57 9.01L16.51 8.95L16.39 8.83L16.31 8.77L16.18 8.67L16.09 8.61L15.97 8.54L15.85 8.48L15.72 8.42L15.57 8.37L15.44 8.34L15.29 8.32L15.17 8.3Z" />
</svg>"#,
    ),
    (
        "hotdog",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 32 32">
	<path d="M0 0h32v32H0z" fill="none" />
	<path fill="currentColor" d="M24.219 4c-1.235 0-1.965.496-2.5 1.313c-.489-.07-.957-.125-1.344-.125c-1.25 0-2.316.628-3.063 1.437c-.722.781-1.19 1.734-1.593 2.688c-.004.003-.028-.004-.031 0c-1.04 1.953-2.145 4.519-5.907 6.28c-2.8 1.321-4.16 3.25-4.5 5.157C4.488 21.246 4 21.98 4 23.313c0 2.078 1.5 3.28 3.375 3.812C8.438 28.265 9.859 29 11.625 29c3.07 0 6.676-2.02 11-6.5h.031C27.434 17.719 29 13.754 29 10.937c0-1.832-.508-3.136-1.469-3.78C27.81 4.878 25.711 4 24.22 4zm-3.844 3.188c.129 0 .3.019.469.03c-.809 2.278-1.63 5.446-4.719 8.532c-2.957 3.023-6.125 3.574-8.5 4.156c.457-.87 1.336-1.715 3-2.5c4.324-2.027 5.832-5.289 6.813-7.125q.033-.046.062-.094c.36-.87.793-1.69 1.281-2.218c.489-.528.965-.782 1.594-.782zM24.969 9c.504-.023 1.074.066 1.75.313c.14.34.281.851.281 1.624c0 2.07-1.2 5.606-5.75 10.157l-.031.031c-2.961 3.07-5.48 4.727-7.469 5.438c-2.332-.149-4.918-1.946 4.125-8.563c3.66-2.676 3.555-8.824 7.094-9" />
</svg>"#,
    ),
    (
        "astronaut",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="M64 224h13.5c24.7 56.5 80.9 96 146.5 96s121.8-39.5 146.5-96H384c8.8 0 16-7.2 16-16v-96c0-8.8-7.2-16-16-16h-13.5C345.8 39.5 289.6 0 224 0S102.2 39.5 77.5 96H64c-8.8 0-16 7.2-16 16v96c0 8.8 7.2 16 16 16m40-88c0-22.1 21.5-40 48-40h144c26.5 0 48 17.9 48 40v24c0 53-43 96-96 96h-48c-53 0-96-43-96-96zm72 72l12-36l36-12l-36-12l-12-36l-12 36l-36 12l36 12zm151.6 113.4C297.7 340.7 262.2 352 224 352s-73.7-11.3-103.6-30.6C52.9 328.5 0 385 0 454.4v9.6c0 26.5 21.5 48 48 48h80v-64c0-17.7 14.3-32 32-32h128c17.7 0 32 14.3 32 32v64h80c26.5 0 48-21.5 48-48v-9.6c0-69.4-52.9-125.9-120.4-133M272 448c-8.8 0-16 7.2-16 16s7.2 16 16 16s16-7.2 16-16s-7.2-16-16-16m-96 0c-8.8 0-16 7.2-16 16v48h32v-48c0-8.8-7.2-16-16-16" />
</svg>"#,
    ),
    (
        "graduate",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="M319.4 320.6L224 416l-95.4-95.4C57.1 323.7 0 382.2 0 454.4v9.6c0 26.5 21.5 48 48 48h352c26.5 0 48-21.5 48-48v-9.6c0-72.2-57.1-130.7-128.6-133.8M13.6 79.8l6.4 1.5v58.4c-7 4.2-12 11.5-12 20.3c0 8.4 4.6 15.4 11.1 19.7L3.5 242c-1.7 6.9 2.1 14 7.6 14h41.8c5.5 0 9.3-7.1 7.6-14l-15.6-62.3C51.4 175.4 56 168.4 56 160c0-8.8-5-16.1-12-20.3V87.1l66 15.9c-8.6 17.2-14 36.4-14 57c0 70.7 57.3 128 128 128s128-57.3 128-128c0-20.6-5.3-39.8-14-57l96.3-23.2c18.2-4.4 18.2-27.1 0-31.5l-190.4-46c-13-3.1-26.7-3.1-39.7 0L13.6 48.2c-18.1 4.4-18.1 27.2 0 31.6" />
</svg>"#,
    ),
    (
        "doctor",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="M224 256c70.7 0 128-57.3 128-128S294.7 0 224 0S96 57.3 96 128s57.3 128 128 128M104 424c0 13.3 10.7 24 24 24s24-10.7 24-24s-10.7-24-24-24s-24 10.7-24 24m216-135.4v49c36.5 7.4 64 39.8 64 78.4v41.7c0 7.6-5.4 14.2-12.9 15.7l-32.2 6.4c-4.3.9-8.5-1.9-9.4-6.3l-3.1-15.7c-.9-4.3 1.9-8.6 6.3-9.4l19.3-3.9V416c0-62.8-96-65.1-96 1.9v26.7l19.3 3.9c4.3.9 7.1 5.1 6.3 9.4l-3.1 15.7c-.9 4.3-5.1 7.1-9.4 6.3l-31.2-4.2c-7.9-1.1-13.8-7.8-13.8-15.9V416c0-38.6 27.5-70.9 64-78.4v-45.2c-2.2.7-4.4 1.1-6.6 1.9c-18 6.3-37.3 9.8-57.4 9.8s-39.4-3.5-57.4-9.8c-7.4-2.6-14.9-4.2-22.6-5.2v81.6c23.1 6.9 40 28.1 40 53.4c0 30.9-25.1 56-56 56s-56-25.1-56-56c0-25.3 16.9-46.5 40-53.4v-80.4C48.5 301 0 355.8 0 422.4v44.8C0 491.9 20.1 512 44.8 512h358.4c24.7 0 44.8-20.1 44.8-44.8v-44.8c0-72-56.8-130.3-128-133.8" />
</svg>"#,
    ),
    (
        "ninja",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="M325.4 289.2L224 390.6L122.6 289.2C54 295.3 0 352.2 0 422.4V464c0 26.5 21.5 48 48 48h352c26.5 0 48-21.5 48-48v-41.6c0-70.2-54-127.1-122.6-133.2M32 192c27.3 0 51.8-11.5 69.2-29.7c15.1 53.9 64 93.7 122.8 93.7c70.7 0 128-57.3 128-128S294.7 0 224 0c-50.4 0-93.6 29.4-114.5 71.8C92.1 47.8 64 32 32 32c0 33.4 17.1 62.8 43.1 80c-26 17.2-43.1 46.6-43.1 80m144-96h96c17.7 0 32 14.3 32 32H144c0-17.7 14.3-32 32-32" />
</svg>"#,
    ),
    (
        "nurse",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="M319.41 320L224 415.39L128.59 320C57.1 323.1 0 381.6 0 453.79A58.21 58.21 0 0 0 58.21 512h331.58A58.21 58.21 0 0 0 448 453.79C448 381.6 390.9 323.1 319.41 320M224 304a128 128 0 0 0 128-128V65.82a32 32 0 0 0-20.76-30L246.47 4.07a64 64 0 0 0-44.94 0l-84.77 31.79A32 32 0 0 0 96 65.82V176a128 128 0 0 0 128 128M184 71.67a5 5 0 0 1 5-5h21.67V45a5 5 0 0 1 5-5h16.66a5 5 0 0 1 5 5v21.67H259a5 5 0 0 1 5 5v16.66a5 5 0 0 1-5 5h-21.67V115a5 5 0 0 1-5 5h-16.66a5 5 0 0 1-5-5V93.33H189a5 5 0 0 1-5-5ZM144 160h160v16a80 80 0 0 1-160 0Z" />
</svg>"#,
    ),
    (
        "secret",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.88em" height="1em" viewBox="0 0 448 512">
	<path d="M0 0h448v512H0z" fill="none" />
	<path fill="currentColor" d="m383.9 308.3l23.9-62.6c4-10.5-3.7-21.7-15-21.7h-58.5c11-18.9 17.8-40.6 17.8-64v-.3c39.2-7.8 64-19.1 64-31.7c0-13.3-27.3-25.1-70.1-33c-9.2-32.8-27-65.8-40.6-82.8c-9.5-11.9-25.9-15.6-39.5-8.8l-27.6 13.8c-9 4.5-19.6 4.5-28.6 0L182.1 3.4c-13.6-6.8-30-3.1-39.5 8.8c-13.5 17-31.4 50-40.6 82.8c-42.7 7.9-70 19.7-70 33c0 12.6 24.8 23.9 64 31.7v.3c0 23.4 6.8 45.1 17.8 64H56.3c-11.5 0-19.2 11.7-14.7 22.3l25.8 60.2C27.3 329.8 0 372.7 0 422.4v44.8C0 491.9 20.1 512 44.8 512h358.4c24.7 0 44.8-20.1 44.8-44.8v-44.8c0-48.4-25.8-90.4-64.1-114.1M176 480l-41.6-192l49.6 32l24 40zm96 0l-32-120l24-40l49.6-32zm41.7-298.5c-3.9 11.9-7 24.6-16.5 33.4c-10.1 9.3-48 22.4-64-25c-2.8-8.4-15.4-8.4-18.3 0c-17 50.2-56 32.4-64 25c-9.5-8.8-12.7-21.5-16.5-33.4c-.8-2.5-6.3-5.7-6.3-5.8v-10.8c28.3 3.6 61 5.8 96 5.8s67.7-2.1 96-5.8v10.8c-.1.1-5.6 3.2-6.4 5.8" />
</svg>"#,
    ),
];

pub fn speaker_icon_by_name(name: &str) -> &'static [u8] {
    SPEAKER_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, svg)| *svg)
        .unwrap_or_else(|| SPEAKER_ICONS[0].1)
}

// ---------- Model Provider Logos ----------

pub const ICON_LOGO_COHERE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M8.27 1.58 L17.67 1.58 C23.5 1.58 23.93 8.49 18.97 10.43 L10.11 13.67 C5.2 15.51 1.31 12.92 1.31 8.6 C1.31 4.39 4.49 1.58 8.27 1.58 Z M1.79 19.34 A3.19 3.19 0 1 0 8.17 19.34 A3.19 3.19 0 1 0 1.79 19.34 Z M13.78 14.65 L16.91 13.46 C20.37 12.27 22.8 14.81 22.8 18.05 C22.8 20.8 20.59 22.64 17.94 22.64 L14.86 22.64 C10.11 22.64 9.57 16.27 13.78 14.65 Z" />
</svg>"#;

pub const ICON_LOGO_PARAKEET: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M1.635 7.146S3.08 5.012 5.97 4.791v-.774C2.77 4.273 0 6.983 0 6.983s1.57 4.536 5.97 4.952v-.824c-3.23-.406-4.335-3.965-4.335-3.965M5.97 9.475v.753c-2.44-.435-3.118-2.972-3.118-2.972S4.023 5.958 5.97 5.747v.828h-.004c-1.021-.123-1.82.83-1.82.83s.448 1.607 1.824 2.07M6 2l-.03 2.017A7 7 0 0 1 6.252 4c3.637-.123 6.007 2.983 6.007 2.983s-2.722 3.31-5.557 3.31q-.39-.002-.732-.065v.883q.292.039.61.04c2.638 0 4.546-1.348 6.394-2.943c.307.246 1.561.842 1.819 1.104c-1.757 1.47-5.852 2.657-8.173 2.657a7 7 0 0 1-.65-.034V14H16l.03-12zm-.03 3.747v-.956a6 6 0 0 1 .282-.015c2.616-.082 4.332 2.248 4.332 2.248S8.73 9.598 6.743 9.598c-.286 0-.542-.046-.773-.123v-2.9c1.018.123 1.223.572 1.835 1.593L9.167 7.02s-.994-1.304-2.67-1.304a5 5 0 0 0-.527.031" />
</svg>"#;

pub const ICON_LOGO_WHISPER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 16 16">
	<path d="M0 0h16v16H0z" fill="none" />
	<path fill="currentColor" d="M14.949 6.547a3.94 3.94 0 0 0-.348-3.273a4.11 4.11 0 0 0-4.4-1.934A4.1 4.1 0 0 0 8.423.2A4.15 4.15 0 0 0 6.305.086a4.1 4.1 0 0 0-1.891.948a4.04 4.04 0 0 0-1.158 1.753a4.1 4.1 0 0 0-1.563.679A4 4 0 0 0 .554 4.72a3.99 3.99 0 0 0 .502 4.731a3.94 3.94 0 0 0 .346 3.274a4.11 4.11 0 0 0 4.402 1.933c.382.425.852.764 1.377.995c.526.231 1.095.35 1.67.346c1.78.002 3.358-1.132 3.901-2.804a4.1 4.1 0 0 0 1.563-.68a4 4 0 0 0 1.14-1.253a3.99 3.99 0 0 0-.506-4.716m-6.097 8.406a3.05 3.05 0 0 1-1.945-.694l.096-.054l3.23-1.838a.53.53 0 0 0 .265-.455v-4.49l1.366.778q.02.011.025.035v3.722c-.003 1.653-1.361 2.992-3.037 2.996m-6.53-2.75a2.95 2.95 0 0 1-.36-2.01l.095.057L5.29 12.09a.53.53 0 0 0 .527 0l3.949-2.246v1.555a.05.05 0 0 1-.022.041L6.473 13.3c-1.454.826-3.311.335-4.15-1.098m-.85-6.94A3.02 3.02 0 0 1 3.07 3.949v3.785a.51.51 0 0 0 .262.451l3.93 2.237l-1.366.779a.05.05 0 0 1-.048 0L2.585 9.342a2.98 2.98 0 0 1-1.113-4.094zm11.216 2.571L8.747 5.576l1.362-.776a.05.05 0 0 1 .048 0l3.265 1.86a3 3 0 0 1 1.173 1.207a2.96 2.96 0 0 1-.27 3.2a3.05 3.05 0 0 1-1.36.997V8.279a.52.52 0 0 0-.276-.445m1.36-2.015l-.097-.057l-3.226-1.855a.53.53 0 0 0-.53 0L6.249 6.153V4.598a.04.04 0 0 1 .019-.04L9.533 2.7a3.07 3.07 0 0 1 3.257.139c.474.325.843.778 1.066 1.303c.223.526.289 1.103.191 1.664zM5.503 8.575L4.139 7.8a.05.05 0 0 1-.026-.037V4.049c0-.57.166-1.127.476-1.607s.752-.864 1.275-1.105a3.08 3.08 0 0 1 3.234.41l-.096.054l-3.23 1.838a.53.53 0 0 0-.265.455zm.742-1.577l1.758-1l1.762 1v2l-1.755 1l-1.762-1z" />
</svg>"#;

pub const ICON_LOGO_MOONSHINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M8.1 6.81L8.27 6.86L8.43 6.96L8.57 7.09L8.68 7.24L8.75 7.41L8.78 7.6L8.78 7.78L8.73 7.96L8.64 8.14L8.39 8.53L8.18 8.9L8.01 9.3L7.88 9.69L7.78 10.11L7.71 10.54L7.68 10.95L7.69 11.39L7.73 11.8L7.81 12.22L7.93 12.63L8.08 13.03L8.26 13.42L8.47 13.77L8.72 14.13L8.99 14.45L9.3 14.76L9.62 15.03L9.98 15.28L10.33 15.49L10.72 15.67L11.12 15.82L11.53 15.94L11.96 16.02L12.36 16.06L12.8 16.07L13.22 16.04L13.65 15.97L14.06 15.87L14.45 15.74L14.85 15.57L15.22 15.36L15.61 15.11L15.78 15.02L15.96 14.98L16.14 14.97L16.33 15L16.5 15.07L16.66 15.17L16.78 15.31L16.88 15.47L16.94 15.64L16.97 15.83L16.95 16.03L16.82 16.62L16.8 16.69L16.62 17.27L16.59 17.34L16.36 17.9L16.33 17.97L16.06 18.51L16.02 18.57L15.7 19.09L15.66 19.15L15.29 19.63L15.25 19.69L14.84 20.14L14.79 20.19L14.35 20.61L14.29 20.66L13.82 21.03L13.76 21.08L13.25 21.41L13.19 21.45L12.66 21.74L12.59 21.77L12.04 22.02L11.97 22.04L11.39 22.24L11.32 22.26L10.74 22.4L10.66 22.42L10.06 22.51L9.99 22.52L9.39 22.57L9.31 22.57L8.71 22.56L8.63 22.55L8.03 22.49L7.95 22.48L7.36 22.37L7.29 22.35L6.7 22.19L6.63 22.17L6.07 21.96L6 21.93L5.45 21.67L5.38 21.63L4.86 21.33L4.8 21.29L4.3 20.94L4.24 20.89L3.78 20.5L3.73 20.45L3.3 20.02L3.25 19.97L2.86 19.51L2.81 19.45L2.46 18.95L2.42 18.89L2.12 18.37L2.08 18.3L1.82 17.75L1.79 17.68L1.58 17.12L1.56 17.05L1.4 16.46L1.38 16.39L1.27 15.8L1.26 15.72L1.2 15.12L1.19 15.05L1.18 14.44L1.19 14.37L1.23 13.76L1.24 13.69L1.33 13.09L1.35 13.02L1.49 12.43L1.51 12.36L1.71 11.78L1.73 11.71L1.98 11.16L2.01 11.09L2.3 10.56L2.34 10.5L2.67 9.99L2.72 9.93L3.09 9.46L3.14 9.4L3.56 8.96L3.61 8.91L4.06 8.5L4.12 8.46L4.6 8.09L4.67 8.05L5.18 7.73L5.24 7.69L5.78 7.42L5.85 7.39L6.41 7.16L6.48 7.13L7.06 6.95L7.13 6.93L7.72 6.81L7.91 6.79ZM20.4 10.43L20.58 10.49L20.74 10.58L20.88 10.7L20.99 10.85L21.07 11.05L21.11 11.19L21.14 11.28L21.18 11.38L21.26 11.54L21.31 11.61L21.35 11.67L21.39 11.72L21.45 11.79L21.52 11.85L21.57 11.89L21.64 11.95L21.71 11.98L21.78 12.02L21.87 12.07L21.96 12.1L22.04 12.13L22.18 12.17L22.36 12.24L22.51 12.34L22.64 12.47L22.74 12.63L22.8 12.81L22.83 12.99L22.81 13.18L22.75 13.36L22.66 13.52L22.54 13.66L22.39 13.77L22.18 13.85L22.04 13.89L21.96 13.92L21.87 13.95L21.78 14L21.64 14.08L21.57 14.13L21.52 14.17L21.45 14.23L21.35 14.35L21.31 14.41L21.26 14.48L21.21 14.57L21.18 14.64L21.14 14.74L21.11 14.83L21.07 14.97L21 15.14L20.9 15.29L20.76 15.42L20.6 15.52L20.43 15.58L20.24 15.61L20.06 15.59L19.88 15.53L19.72 15.44L19.58 15.31L19.47 15.16L19.39 14.96L19.35 14.82L19.32 14.73L19.28 14.65L19.23 14.54L19.2 14.48L19.16 14.41L19.11 14.34L19.06 14.28L19.02 14.23L18.95 14.17L18.9 14.13L18.82 14.07L18.77 14.04L18.68 13.99L18.61 13.96L18.51 13.92L18.43 13.89L18.29 13.85L18.11 13.79L17.96 13.68L17.83 13.55L17.73 13.39L17.67 13.21L17.65 13.03L17.66 12.84L17.72 12.66L17.81 12.5L17.93 12.36L18.09 12.25L18.29 12.17L18.43 12.13L18.51 12.1L18.61 12.06L18.68 12.03L18.77 11.98L18.82 11.95L18.9 11.89L18.95 11.85L19.02 11.79L19.06 11.74L19.11 11.68L19.16 11.61L19.24 11.47L19.28 11.37L19.32 11.29L19.35 11.19L19.39 11.06L19.45 10.89L19.56 10.73L19.69 10.6L19.85 10.5L20.03 10.44L20.21 10.42ZM16.77 2.05L16.95 2.11L17.11 2.2L17.25 2.33L17.36 2.48L17.44 2.68L17.52 2.95L17.6 3.2L17.69 3.43L17.79 3.64L17.9 3.84L18.01 4.03L18.13 4.2L18.27 4.37L18.57 4.67L18.74 4.81L18.91 4.93L19.1 5.04L19.3 5.15L19.51 5.25L19.74 5.34L19.99 5.42L20.26 5.5L20.43 5.57L20.59 5.67L20.72 5.8L20.82 5.96L20.88 6.14L20.91 6.32L20.89 6.51L20.83 6.69L20.74 6.85L20.62 6.99L20.47 7.1L20.26 7.18L20 7.26L19.75 7.34L19.51 7.43L19.3 7.53L19.1 7.64L18.91 7.76L18.74 7.88L18.42 8.16L18.27 8.32L18.13 8.49L18.02 8.65L17.9 8.84L17.69 9.26L17.6 9.49L17.52 9.74L17.44 10.01L17.38 10.19L17.27 10.34L17.14 10.47L16.98 10.57L16.8 10.63L16.62 10.66L16.43 10.64L16.25 10.58L16.09 10.49L15.95 10.37L15.84 10.22L15.76 10.01L15.68 9.74L15.6 9.49L15.51 9.26L15.41 9.06L15.3 8.85L15.18 8.66L15.06 8.49L14.92 8.32L14.78 8.16L14.62 8.02L14.45 7.88L14.28 7.76L14.1 7.64L13.68 7.43L13.45 7.34L13.2 7.26L12.93 7.18L12.75 7.11L12.6 7.01L12.47 6.88L12.37 6.72L12.31 6.54L12.29 6.35L12.3 6.17L12.36 5.99L12.45 5.83L12.58 5.69L12.73 5.58L12.93 5.5L13.2 5.42L13.45 5.34L13.68 5.25L13.89 5.15L14.09 5.04L14.28 4.93L14.45 4.81L14.63 4.66L14.77 4.53L14.93 4.37L15.06 4.2L15.18 4.03L15.3 3.84L15.41 3.64L15.51 3.43L15.6 3.2L15.68 2.95L15.76 2.68L15.83 2.5L15.93 2.35L16.07 2.22L16.22 2.12L16.4 2.06L16.59 2.04Z" />
</svg>"#;

pub const ICON_LOGO_KOMMA: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M6.727 24c0-.555-.044-1.02.02-1.469c.027-.191.25-.396.433-.511c.887-.563 1.85-1.013 2.677-1.659c2.676-2.092 4.262-4.846 4.349-8.424c.024-1.015-.35-1.27-1.202-.873c-2.463 1.142-5.112.472-6.525-1.65c-1.541-2.316-1.324-5.4.523-7.422C9.36-.59 13.242-.668 15.919 1.8c1.603 1.478 2.365 3.386 2.555 5.557c.637 7.271-3.01 13.265-9.649 15.898c-.657.26-1.33.475-2.098.746" />
</svg>"#;

pub const ICON_LOGO_PYANNOTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<g fill="currentColor">
		<path d="M3.505 2.365A41 41 0 0 1 9 2q2.796.002 5.495.365c1.247.167 2.18 1.108 2.435 2.268a5 5 0 0 0-.577-.069a43 43 0 0 0-4.706 0C9.229 4.696 7.5 6.727 7.5 8.998v2.24c0 1.413.67 2.735 1.76 3.562l-2.98 2.98A.75.75 0 0 1 5 17.25v-3.443q-.752-.072-1.495-.172C2.033 13.438 1 12.162 1 10.72V5.28c0-1.441 1.033-2.717 2.505-2.914" />
		<path d="M14 6q-1.144 0-2.271.062C10.157 6.148 9 7.472 9 8.998v2.24c0 1.519 1.147 2.839 2.71 2.935q.321.02.642.034c.2.009.385.09.518.224l2.35 2.35a.75.75 0 0 0 1.28-.531v-2.07c1.453-.195 2.5-1.463 2.5-2.915V8.998c0-1.526-1.157-2.85-2.729-2.936A42 42 0 0 0 14 6" />
	</g>
</svg>"#;

pub const ICON_DOWNLOAD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 0 0 3 3h10a3 3 0 0 0 3-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
</svg>"#;

pub const ICON_UNINSTALL_MODEL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5">
		<path stroke-linejoin="round" d="M11 22c-.818 0-1.6-.33-3.163-.99C3.946 19.366 2 18.543 2 17.16V7m9 15V11.355M11 22c.617 0 1.12-.188 2-.563M20 7v5" />
		<path d="m16 15l3 3m0 0l3 3m-3-3l-3 3m3-3l3-3" />
		<path stroke-linejoin="round" d="M7.326 9.691L4.405 8.278C2.802 7.502 2 7.114 2 6.5s.802-1.002 2.405-1.778l2.92-1.413C9.13 2.436 10.03 2 11 2s1.871.436 3.674 1.309l2.921 1.413C19.198 5.498 20 5.886 20 6.5s-.802 1.002-2.405 1.778l-2.92 1.413C12.87 10.564 11.97 11 11 11s-1.871-.436-3.674-1.309M5 12l2 1m9-9L6 9" />
	</g>
</svg>"#;

// ---------- Note Enhancement Template Icons ----------

pub const ICON_TEMPLATE_LECTURE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 14 14">
	<path d="M0 0h14v14H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M8.75 1.75C8.75 2.87 8.12 3.5 7 3.5s-1.75-.63-1.75-1.75S5.88 0 7 0s1.75.63 1.75 1.75M4.608 6.498c-.365 0-.6-.379-.376-.667C4.86 5.021 5.847 4.5 7 4.5s2.138.52 2.767 1.331c.224.288-.011.667-.376.667zm7.202 2a.75.75 0 0 1-.75.75h-.48c-.05 1.103-.357 2.336-.673 3.252h.273a.75.75 0 1 1 0 1.5H3.82a.75.75 0 0 1 0-1.5h.273c-.316-.916-.622-2.15-.673-3.252h-.47a.75.75 0 0 1 0-1.5h8.11a.75.75 0 0 1 .75.75" clip-rule="evenodd" />
</svg>"#;

pub const ICON_TEMPLATE_BRAINSTORM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="currentColor">
		<path d="M12 .75a8.25 8.25 0 0 0-4.135 15.39c.686.398 1.115 1.008 1.134 1.623a.75.75 0 0 0 .577.706q.528.124 1.074.195c.323.041.6-.218.6-.544v-4.661a7 7 0 0 1-.937-.171a.75.75 0 1 1 .374-1.453a5.26 5.26 0 0 0 2.626 0a.75.75 0 1 1 .374 1.452a7 7 0 0 1-.937.172v4.66a.54.54 0 0 0 .6.545q.546-.07 1.074-.195a.75.75 0 0 0 .577-.706c.02-.615.448-1.225 1.134-1.623A8.25 8.25 0 0 0 12 .75" />
		<path fill-rule="evenodd" d="M9.013 19.9a.75.75 0 0 1 .877-.597a11.3 11.3 0 0 0 4.22 0a.75.75 0 1 1 .28 1.473a12.8 12.8 0 0 1-4.78 0a.75.75 0 0 1-.597-.876m.741 2.444a.75.75 0 0 1 .824-.668a13.7 13.7 0 0 0 2.844 0a.75.75 0 1 1 .156 1.492a15 15 0 0 1-3.156 0a.75.75 0 0 1-.668-.824" clip-rule="evenodd" />
	</g>
</svg>"#;

pub const ICON_TEMPLATE_TEAM_SYNC: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 28 28">
	<path d="M0 0h28v28H0z" fill="none" />
	<path fill="currentColor" d="M9.5 13a4.5 4.5 0 1 0 0-9a4.5 4.5 0 0 0 0 9m14-3.5a3.5 3.5 0 1 1-7 0a3.5 3.5 0 0 1 7 0M2 17.25A2.25 2.25 0 0 1 4.25 15h10.5q.298.001.573.074A7.48 7.48 0 0 0 13 20.5c0 .665.086 1.309.249 1.922c-.975.355-2.203.578-3.749.578C2 23 2 17.75 2 17.75zm12 3.25a6.5 6.5 0 1 0 13 0a6.5 6.5 0 0 0-13 0m5.349-4.08A4 4 0 0 1 24 18.313V17.5a.5.5 0 0 1 1 0v2a.5.5 0 0 1-.5.5h-2a.5.5 0 0 1 0-1h.727a2.998 2.998 0 0 0-4.848-.871a.5.5 0 0 1-.707-.707a4 4 0 0 1 1.677-1.003m2.302 8.16A4 4 0 0 1 17 22.687v.814a.5.5 0 0 1-1 0v-2a.5.5 0 0 1 .5-.5h2a.5.5 0 0 1 0 1h-.727a2.998 2.998 0 0 0 4.848.871a.5.5 0 0 1 .707.707a4 4 0 0 1-1.677 1.003" />
</svg>"#;

pub const ICON_TEMPLATE_INTERVIEW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="currentColor" d="M2 7a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2a5 5 0 0 1-5 5H9c-.749 0-1.737.152-2.293.707l-1 1a1.71 1.71 0 0 1-1.498.485c-.461-.078-.866-.328-1.193-.655a3.4 3.4 0 0 1-.732-1.116A3.7 3.7 0 0 1 2 13Zm20 4v6c0 .488-.097.971-.284 1.421a3.4 3.4 0 0 1-.732 1.116c-.327.327-.732.577-1.193.655a1.71 1.71 0 0 1-1.498-.485l-1-1C16.737 18.152 15.749 18 15 18H9a1 1 0 0 1 0-2h6c1.317 0 2.748.335 3.707 1.293l.846.846c.295-.28.447-.74.447-1.139v-6a1 1 0 0 0-1-1a1 1 0 0 1 0-2a3 3 0 0 1 3 3" />
</svg>"#;

pub const ICON_TEMPLATE_MEDIA_INTERVIEW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none">
		<path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6 19a9.99 9.99 0 0 1-4-8C2 5.477 6.477 1 12 1s10 4.477 10 10a9.99 9.99 0 0 1-4 8" />
		<path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7.528 15a6 6 0 1 1 8.944 0" />
		<path fill="currentColor" fill-rule="evenodd" d="M9.25 11a2.75 2.75 0 1 1 5.5 0a2.75 2.75 0 0 1-5.5 0" clip-rule="evenodd" />
		<path fill="currentColor" d="M15.078 21.487a2.75 2.75 0 0 1-2.713 2.297h-.611a2.75 2.75 0 0 1-2.713-2.297l-.509-3.054c-.24-1.438.899-2.548 2.002-3.283c1.378-.919 1.852-.81 3.05-.01c1.058.704 2.242 1.855 2.002 3.293z" />
	</g>
</svg>"#;
