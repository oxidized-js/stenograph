import {defineConfig } from "@rslib/core"

export default defineConfig({
	lib: [
		{
			id: "stenograph",
			bundle: false,
			dts: {
				isolated: true
			},
			source: {
				entry: {
					index: ["./ts/**"]
				}
			}
		}
	]
})