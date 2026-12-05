// The logo at the top left of every screen: a click goes back to the home
// screen (docs/07-interface.md §3.1).

/** The logo, then the screen's title. */
export function brandTitle(title: string, goHome: () => void): HTMLElement {
  const brand = document.createElement("div");
  brand.className = "home-brand";
  const logo = document.createElement("button");
  logo.type = "button";
  logo.className = "home-logo";
  logo.title = "Home";
  logo.setAttribute("aria-label", "Home");
  const image = document.createElement("img");
  image.src = "/favicon.svg";
  image.alt = "";
  logo.append(image);
  logo.addEventListener("click", goHome);
  const heading = document.createElement("h1");
  heading.className = "home-title";
  heading.textContent = title;
  brand.append(logo, heading);
  return brand;
}
