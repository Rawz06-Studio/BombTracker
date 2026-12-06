// The logo at the top left of every screen: a click goes back to the home
// screen (docs/07-interface.md §3.1).

/** The logo, then the screen's title. */
export function brandTitle(title: string, goHome: () => void): HTMLElement {
  const brand = document.createElement("div");
  brand.className = "home-brand flex items-center gap-3";
  const logo = document.createElement("button");
  logo.type = "button";
  logo.className =
    "home-logo flex cursor-pointer rounded-control transition-opacity duration-150 hover:opacity-80 outline-none focus-visible:ring-2 focus-visible:ring-spark/70";
  logo.title = "Home";
  logo.setAttribute("aria-label", "Home");
  const image = document.createElement("img");
  image.src = "/favicon.svg";
  image.alt = "";
  image.className = "h-8 w-8";
  logo.append(image);
  logo.addEventListener("click", goHome);
  const heading = document.createElement("h1");
  heading.className = "home-title m-0 text-lg font-semibold tracking-tight";
  heading.textContent = title;
  brand.append(logo, heading);
  return brand;
}
