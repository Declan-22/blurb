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
		<path d="M7.5 14.5c0-3.3 0-4.95 1.025-5.975S11.2 7.5 14.5 7.5s4.95 0 5.975 1.025S21.5 11.2 21.5 14.5s0 4.95-1.025 5.975S17.8 21.5 14.5 21.5s-4.95 0-5.975-1.025S7.5 17.8 7.5 14.5" />
		<path d="M7.5 16.5c-1.396 0-2.095 0-2.656-.196a3.5 3.5 0 0 1-2.148-2.148C2.5 13.595 2.5 12.896 2.5 11.5v-2c0-3.3 0-4.95 1.025-5.975S6.2 2.5 9.5 2.5h2c1.396 0 2.095 0 2.656.196a3.5 3.5 0 0 1 2.148 2.148c.196.561.196 1.26.196 2.656" />
	</g>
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

pub use crate::filled_icons::{FILLED_ICONS, filled_icon_by_name as icon_by_name};
