// Theme switch and the small-screen menu. The site works without this file: the navigation
// stays visible and the theme follows the system. The theme button shows an icon (CSS picks it from
// the theme on the page); this file keeps its name and tooltip current for screen readers.
(function () {
  var root = document.documentElement;
  var themeButton = document.getElementById("theme-btn");
  var menuButton = document.getElementById("menu-btn");
  var nav = document.getElementById("site-nav");
  var themes = ["system", "light", "dark"];

  function storedTheme() {
    try {
      return localStorage.getItem("tether-theme") || "system";
    } catch (e) {
      return "system";
    }
  }

  function describe(value) {
    themeButton.setAttribute("aria-label", "Theme: " + value);
    themeButton.title = "Theme: " + value + ". Press to change.";
  }

  function applyTheme(value) {
    if (value === "system") {
      delete root.dataset.theme;
    } else {
      root.dataset.theme = value;
    }
    describe(value);
    try {
      localStorage.setItem("tether-theme", value);
    } catch (e) {}
  }

  if (themeButton) {
    describe(storedTheme());
    themeButton.addEventListener("click", function () {
      var next = themes[(themes.indexOf(storedTheme()) + 1) % themes.length];
      applyTheme(next);
    });
  }

  function setMenu(open) {
    nav.dataset.open = open ? "true" : "false";
    menuButton.setAttribute("aria-expanded", open ? "true" : "false");
  }

  if (menuButton && nav) {
    setMenu(false);
    menuButton.addEventListener("click", function () {
      setMenu(nav.dataset.open !== "true");
    });
    nav.addEventListener("click", function (event) {
      if (event.target.closest("a")) setMenu(false);
    });
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && nav.dataset.open === "true") {
        setMenu(false);
        menuButton.focus();
      }
    });
  }
})();
