// Criado pelo Crivo. Diga onde o projeto está no ar com a variável CRIVO_URL.
module.exports = {
  testDir: __dirname,
  testMatch: "**/*.spec.ts",
  reporter: "line",
  timeout: 60_000,
  use: { headless: true, screenshot: "only-on-failure", baseURL: process.env.CRIVO_URL },
};
