const output = document.querySelector("#output");

async function showResponse(label, url, options) {
  output.textContent += `${label}\n`;
  try {
    const response = await fetch(url, options);
    const body = await response.text();
    output.textContent += `${response.status}\n${body}\n\n`;
  } catch (error) {
    output.textContent += `Request failed: ${error}\n\n`;
  }
}

document.querySelector("#server").addEventListener("click", () => {
  showResponse("GET /api/v1/server", "/api/v1/server");
});

document.querySelector("#workspace").addEventListener("click", () => {
  showResponse("POST /api/v1/workspace", "/api/v1/workspace", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: "ana", organization_name: "Ceiba local" }),
  });
});

document.querySelector("#me").addEventListener("click", () => {
  showResponse("GET /api/v1/me", "/api/v1/me");
});