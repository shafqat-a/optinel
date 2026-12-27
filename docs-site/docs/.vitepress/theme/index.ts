import { h } from "vue";
import { useData, type Theme } from "vitepress";
import DefaultTheme from "vitepress/theme";
import "./custom.css";

// VitePress hides its site footer on pages with a sidebar. Show the same
// localized credit above the guide navigation. Index pages credit the fork up top.
export default {
  extends: DefaultTheme,
  Layout() {
    const { page, theme } = useData();
    return h(DefaultTheme.Layout, null, {
      "doc-footer-before": () => {
        const message = theme.value.footer?.message;
        if (!message || /(?:^|\/)(index|settings-shortcuts)\.md$/.test(page.value.relativePath)) return null;
        return h("p", { class: "fork-credit", innerHTML: message });
      }
    });
  }
} satisfies Theme;
