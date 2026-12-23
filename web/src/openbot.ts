// Adapted from CopilotKit/OpenBot 9d046e09, MIT. See docs/licenses/OpenBot-MIT.txt.
export function isHttpEndpointUrl(value: string): boolean {
  try {
    const url = new URL(value.trim());
    return (
      (url.protocol === "http:" || url.protocol === "https:") &&
      url.host.length > 0 &&
      // Some browser URL parsers preserve hostname spaces as percent escapes.
      !/\s/.test(decodeURIComponent(url.hostname))
    );
  } catch {
    return false;
  }
}

export function endpointIdentity(baseUrl: string | undefined): string {
  if (!baseUrl) return "";
  try {
    return new URL(baseUrl.trim()).href.replace(/\/+$/, "");
  } catch {
    return "";
  }
}

export function endpointReady(baseUrl:string,model:string,fixedPreset:boolean,apiKey:string,savedEndpointKey:boolean){
 const endpointModel=model.trim();
 return isHttpEndpointUrl(baseUrl) && endpointModel.length>0 &&
 (!fixedPreset || apiKey.trim().length>0 || savedEndpointKey);
}

// Copied Google preset from shared/ai-providers.ts at the revision above.
export const ENDPOINT_PRESETS = {
  google: {
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai/",
    model: "gemini-3.8-flash",
    keyUrl: "https://aistudio.google.com/apikey",
    keyLink: "Get a Google Gemini API key",
  },
} as const;
