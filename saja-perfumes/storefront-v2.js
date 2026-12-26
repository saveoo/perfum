(() => {
  "use strict";

  let FREE_SHIPPING_THRESHOLD = 800;

  // إعدادات الموقع: عدّل هنا بعد ما تحدد البيانات
  const SITE = {
    // رقم واتساب الاستقبال بصيغة دولية بدون + أو مسافات، مثال: 201001234567. فارغ = الطلب غير مفعّل
    whatsapp: "",
    // نطاق Plausible للتحليلات، مثال: saja-perfumes.surge.sh. فارغ = غير مفعّل
    analyticsDomain: "",
    // البريد الذي يظهر في صفحة تواصل معنا
    email: "",
    // رسوم الشحن للطلبات الأقل من حد الشحن المجاني
    shippingFee: 60
  };

  const GOVERNORATES = [
    "القاهرة", "الجيزة", "الإسكندرية", "الدقهلية", "البحر الأحمر", "البحيرة", "الفيوم", "الغربية",
    "الإسماعيلية", "المنوفية", "المنيا", "القليوبية", "الوادي الجديد", "السويس", "أسوان", "أسيوط",
    "بني سويف", "بورسعيد", "دمياط", "الشرقية", "جنوب سيناء", "كفر الشيخ", "مطروح", "الأقصر", "قنا",
    "شمال سيناء", "سوهاج"
  ];

  let PRODUCTS = [
    {
      id: "saja-oud",
      name: "العود الأسمَر",
      category: "oud",
      family: "عود وشرقي",
      badge: "الأكثر مبيعاً",
      image: "images/hero-oud.jpg",
      shortNotes: "عود كمبودي، زعفران، عنبر مدخّن",
      description:
        "تركيبة مسائية دافئة تستهلها حدة الزعفران الأحمر، ثم تستقر على قلب من الورد التركي وقاعدة طويلة من العود الكمبودي والعنبر المدخّن.",
      story:
        "صُمّم هذا العطر ليكون التوقيع الرئيسي لدار سَجَى. يُعتّق المزيج داخل أوانٍ زجاجية معتمة لمدة ثمانية أسابيع حتى تهدأ حدّة التوابل وتندمج مع راتنج العود بسلاسة.",
      pyramid: {
        top: "زعفران أحمر، هيل أخضر، برغموت",
        heart: "ورد تركي، بخور عُماني، جلد ناعم",
        base: "عود كمبودي، عنبر مدخّن، خشب الصندل"
      },
      longevity: 95,
      sillage: 88,
      prices: { 50: 780, 100: 1290 },
      featured: true
    },
    {
      id: "white-petal",
      name: "بتلة الغسق",
      category: "floral",
      family: "زهري",
      badge: "جديد",
      image: "images/perfume-rose.jpg",
      shortNotes: "ياسمين سامباك، ورد دمشقي، مسك أبيض",
      description:
        "عطر زهري هادئ يبتعد عن الحلاوة الزائدة، يوازن بين نضارة الكمثرى الخضراء ورقّة الياسمين فوق قاعدة نظيفة من المسك الأبيض.",
      story:
        "مستوحى من هدوء الحدائق قبيل الغروب، حيث تلتقي برودة الندى بعطر الزهور البيضاء دون مبالغة.",
      pyramid: {
        top: "كمثرى خضراء، زهر البرتقال، فلفل وردي",
        heart: "ياسمين سامباك، ورد دمشقي، سوسن",
        base: "مسك أبيض، خشب الكشمير، أمبروكسان"
      },
      longevity: 82,
      sillage: 70,
      prices: { 50: 690, 100: 1120 },
      featured: true
    },
    {
      id: "bergamot-dawn",
      name: "فجر كالابريا",
      category: "citrus",
      family: "حمضي ومنعش",
      badge: "",
      image: "images/perfume-citrus.jpg",
      shortNotes: "برغموت إيطالي، شاي أخضر، نجيل الهند",
      description:
        "نفحة صباحية صافية تفتح الحواس بقشر البرغموت الطازج واليوسفي، تلتقي بأوراق الشاي الأخضر وخشب الأرز الخفيف.",
      story:
        "بُني على زيت البرغموت المعصور على البارد من جنوب إيطاليا ليعطي انطلاقة نظيفة ومشرقة تلائم الصباح والأجواء الدافئة.",
      pyramid: {
        top: "برغموت كالابريا، ليمون صقلي، يوسفي",
        heart: "شاي أخضر، نيرولي، ريحان حلو",
        base: "نجيل الهند، أرز أطلسي، مسك خفيف"
      },
      longevity: 74,
      sillage: 64,
      prices: { 50: 620, 100: 980 },
      featured: true
    },
    {
      id: "smoked-cedar",
      name: "أرز الظلال",
      category: "woody",
      family: "خشبي",
      badge: "محدود",
      image: "images/perfume-wood.jpg",
      shortNotes: "خشب الأرز، إليمي، تبغ فاتح",
      description:
        "خشبي جاف ومتزن يستحضر هدوء المكتبات القديمة، حيث تتداخل نغمات الأرز المدخّن مع راتنج الإليمي ولمسة تبغ دافئة.",
      story:
        "إصدار موسمي بكميات صغيرة يركّز على الأخشاب الجافة والراتنجات الصافية بعيداً عن الفانيليا الثقيلة.",
      pyramid: {
        top: "فلفل أسود، عرعر، جريب فروت",
        heart: "راتنج الإليمي، خشب الغاياك، تبغ فاتح",
        base: "أرز فرجينيا، باتشولي، طحلب البلوط"
      },
      longevity: 90,
      sillage: 78,
      prices: { 50: 740, 100: 1190 },
      featured: false
    },
    {
      id: "amber-silk",
      name: "حرير العنبر",
      category: "oud",
      family: "عود وشرقي",
      badge: "",
      image: "images/hero-oud.jpg",
      shortNotes: "عنبر ذهبي، فانيليا جافة، بنزوين",
      description:
        "لمسة شرقية ناعمة تمنح دفئاً يومياً دون ثقل، ترتكز على راتنج البنزوين والفانيليا غير المحلّاة مع قليل من القرفة.",
      story:
        "تفسير هادئ ومعاصر للعنبر الشرقي التقليدي، صُمّم للارتداء اليومي طوال فصول الخريف والشتاء.",
      pyramid: {
        top: "قرفة سيلانية، برتقال دموي",
        heart: "لابدانوم، بنزوين سيامي، تونكا",
        base: "عنبر ذهبي، فانيليا جافة، خشب الصندل"
      },
      longevity: 88,
      sillage: 80,
      prices: { 50: 720, 100: 1160 },
      featured: false
    },
    {
      id: "fig-stone",
      name: "تين الحجر",
      category: "woody",
      family: "خشبي",
      badge: "",
      image: "images/perfume-wood.jpg",
      shortNotes: "ورق التين، حليب جوز الهند، صندل",
      description:
        "عطر أخضر خشبي مستوحى من حدائق البحر المتوسط في الظهيرة، يمزج مرارة ورق التين بدفء خشب الصندل الناعم.",
      story:
        "يجمع بين خضرة الأوراق الحجرية ولمسة خشبية كريمية ناعمة تترك أثراً لطيفاً على الملابس والبشرة.",
      pyramid: {
        top: "ورق التين الأخضر، برغموت",
        heart: "ثمرة التين، لمسة حليب ناعمة، شاي أسود",
        base: "خشب الصندل، أرز أبيض، مسك"
      },
      longevity: 80,
      sillage: 68,
      prices: { 50: 660, 100: 1050 },
      featured: false
    }
  ];

  // State
  let selectedSizes = Object.fromEntries(PRODUCTS.map((p) => [p.id, 100]));
  let cart = loadCart();
  let wishlist = loadList("saja_wishlist_v1");
  let toastTimer = null;

  function loadList(key) {
    try {
      const raw = localStorage.getItem(key);
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }

  function saveList(key, val) {
    try {
      localStorage.setItem(key, JSON.stringify(val));
    } catch {}
  }

  function toggleWishlist(productId) {
    if (wishlist.includes(productId)) {
      wishlist = wishlist.filter((id) => id !== productId);
      showToast("تمت الإزالة من المفضّلة");
    } else {
      wishlist.push(productId);
      showToast("أُضيف العطر إلى المفضّلة ♥");
    }
    saveList("saja_wishlist_v1", wishlist);
    document.querySelectorAll(`[data-wish="${productId}"]`).forEach((btn) => {
      const active = wishlist.includes(productId);
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
  }

  function recordRecentlyViewed(productId) {
    const recent = loadList("saja_recent_v1").filter((id) => id !== productId);
    recent.unshift(productId);
    saveList("saja_recent_v1", recent.slice(0, 4));
  }

  function loadCart() {
    try {
      const raw = localStorage.getItem("saja_cart_v1");
      const data = raw ? JSON.parse(raw) : [];
      return Array.isArray(data)
        ? data.filter((i) => findProduct(i?.id)?.prices[i.size] && i.qty > 0)
        : [];
    } catch {
      return [];
    }
  }

  function saveCart() {
    try {
      localStorage.setItem("saja_cart_v1", JSON.stringify(cart));
    } catch {
      // ignore storage quota errors
    }
  }

  function formatPrice(amount) {
    return `${Number(amount || 0).toLocaleString("en-US")} ج.م`;
  }

  function escapeHTML(value) {
    return String(value ?? "").replace(/[&<>"']/g, (char) => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
    })[char]);
  }

  function safeImageUrl(value) {
    try {
      const url = new URL(String(value || "images/hero-oud.jpg"), window.location.origin);
      if (url.origin !== window.location.origin || !/^\/images\/[a-z0-9._/-]+$/i.test(url.pathname) || url.pathname.includes("..")) {
        return "/images/hero-oud.jpg";
      }
      return url.pathname;
    } catch {
      return "/images/hero-oud.jpg";
    }
  }

  function findProduct(id) {
    return PRODUCTS.find((p) => p.id === id);
  }

  function showToast(message) {
    const toastEl = document.getElementById("toast");
    if (!toastEl) return;
    toastEl.textContent = message;
    toastEl.hidden = false;
    requestAnimationFrame(() => toastEl.classList.add("is-visible"));
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastEl.classList.remove("is-visible");
      setTimeout(() => {
        toastEl.hidden = true;
      }, 220);
    }, 2400);
  }

  /* ================= Product Card HTML ================= */
  function productCardHTML(p) {
    const id = String(p.id ?? "");
    const idAttr = escapeHTML(id);
    const idUrl = encodeURIComponent(id);
    const name = escapeHTML(p.name);
    const family = escapeHTML(p.family);
    const notes = escapeHTML(p.shortNotes);
    const image = escapeHTML(safeImageUrl(p.image));
    const size = selectedSizes[id] || 100;
    const price = p.prices[size];
    const outOfStock = typeof p.stock === "number" && Number.isFinite(p.stock) && p.stock <= 0;
    const badge = escapeHTML(p.badge);
    const badgeHtml = outOfStock
      ? `<span class="product-badge" style="background:#f9ebe9; color:var(--danger);">نفد المخزون</span>`
      : badge
        ? `<span class="product-badge">${badge}</span>`
        : "";

    const wished = wishlist.includes(id);
    return `
      <article class="product-card" data-id="${idAttr}" data-reveal>
        <div style="position:relative;">
          <button type="button" class="wishlist-btn ${wished ? "is-active" : ""}" data-wish="${idAttr}" aria-pressed="${wished}" aria-label="إضافة ${name} إلى المفضّلة">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"></path>
            </svg>
          </button>
          <a class="product-image-link" href="product.html?id=${idUrl}" aria-label="عرض صفحة عطر ${name}">
            <img src="${image}" alt="زجاجة عطر ${name}" loading="lazy" width="600" height="600" />
            ${badgeHtml}
          </a>
        </div>
        <div class="product-info">
          <div class="product-meta">
            <span class="product-family">${family}</span>
            <span class="product-price" data-price-for="${idAttr}">${formatPrice(price)}</span>
          </div>
          <h3 class="product-name">
            <a href="product.html?id=${idUrl}">${name}</a>
          </h3>
          <p class="product-notes">${notes}</p>
          <div class="size-row" role="group" aria-label="اختيار الحجم لعطر ${name}">
            <button type="button" class="size-pill ${size === 50 ? "is-selected" : ""}" data-size="50" data-product="${idAttr}">50 مل</button>
            <button type="button" class="size-pill ${size === 100 ? "is-selected" : ""}" data-size="100" data-product="${idAttr}">100 مل</button>
          </div>
          <div class="card-actions">
            <button type="button" class="btn btn-primary" data-add="${idAttr}" ${outOfStock ? "disabled" : ""}>${outOfStock ? "نفد المخزون" : "أضف إلى السلة"}</button>
            <a class="btn btn-ghost" href="product.html?id=${idUrl}">عرض المنتج</a>
          </div>
        </div>
      </article>
    `;
  }

  /* ================= Home Page Featured ================= */
  function initHomePage() {
    const featuredGrid = document.getElementById("featured-grid");
    if (!featuredGrid) return;
    const featured = PRODUCTS.filter((p) => p.featured).slice(0, 3);
    featuredGrid.innerHTML = featured.map(productCardHTML).join("");
  }

  /* ================= Shop Page ================= */
  function initShopPage() {
    const grid = document.getElementById("shop-grid");
    if (!grid) return;

    const params = new URLSearchParams(window.location.search);
    let activeFilter = params.get("category");
    if (!PRODUCTS.some((p) => p.category === activeFilter)) activeFilter = "all";
    let sortBy = "default";

    const filterTabs = document.querySelectorAll(".filter-tab");
    const sortSelect = document.getElementById("shop-sort");
    const searchInput = document.getElementById("shop-search");
    const countLabel = document.getElementById("shop-count");
    let searchTerm = "";

    function renderShop() {
      let list =
        activeFilter === "wishlist"
          ? PRODUCTS.filter((p) => wishlist.includes(p.id))
          : activeFilter === "all"
            ? [...PRODUCTS]
            : PRODUCTS.filter((p) => p.category === activeFilter);

      if (searchTerm) {
        const q = searchTerm.toLowerCase();
        list = list.filter((p) =>
          `${p.name} ${p.shortNotes} ${p.description} ${p.pyramid.top} ${p.pyramid.heart} ${p.pyramid.base}`
            .toLowerCase()
            .includes(q)
        );
      }

      if (sortBy === "price-asc") {
        list.sort((a, b) => a.prices[100] - b.prices[100]);
      } else if (sortBy === "price-desc") {
        list.sort((a, b) => b.prices[100] - a.prices[100]);
      }

      if (countLabel) {
        countLabel.textContent = `عرض ${list.length} من أصل ${PRODUCTS.length} عطور`;
      }

      filterTabs.forEach((t) => {
        const active = t.dataset.filter === activeFilter;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });

      grid.innerHTML = list.map(productCardHTML).join("");
      grid.querySelectorAll("[data-reveal]").forEach((el) => el.classList.add("is-in"));
    }

    filterTabs.forEach((tab) => {
      tab.addEventListener("click", () => {
        activeFilter = tab.dataset.filter;
        const url = new URL(window.location);
        if (activeFilter === "all") url.searchParams.delete("category");
        else url.searchParams.set("category", activeFilter);
        window.history.replaceState({}, "", url);
        renderShop();
      });
    });

    if (sortSelect) {
      sortSelect.addEventListener("change", () => {
        sortBy = sortSelect.value;
        renderShop();
      });
    }

    if (searchInput) {
      searchInput.addEventListener("input", () => {
        searchTerm = searchInput.value.trim();
        renderShop();
      });
    }

    const wishBtn = document.getElementById("shop-wish-filter");
    if (wishBtn) {
      wishBtn.addEventListener("click", () => {
        activeFilter = activeFilter === "wishlist" ? "all" : "wishlist";
        wishBtn.classList.toggle("is-active", activeFilter === "wishlist");
        renderShop();
      });
    }

    renderShop();
  }

  /* ================= Product Detail Page ================= */
  function initProductPage() {
    const pdpRoot = document.getElementById("pdp-root");
    if (!pdpRoot) return;

    const params = new URLSearchParams(window.location.search);
    const id = params.get("id") || "saja-oud";
    const product = findProduct(id) || PRODUCTS[0];

    document.title = `${product.name} — سَجَى`;

    // Product SEO follows the catalog record instead of a generic template.
    const productDescription = (product.shortNotes ? `${product.shortNotes}. ` : "") + (product.description || `اكتشف عطر ${product.name} من دار سَجَى.`);
    const productUrl = new URL("product.html", window.location.origin);
    productUrl.searchParams.set("id", product.id);
    const productImage = new URL(safeImageUrl(product.image), window.location.origin).href;
    const setMeta = (kind, name, value) => {
      let node = document.head.querySelector(`meta[${kind}="${name}"]`);
      if (!node) {
        node = document.createElement("meta");
        node.setAttribute(kind, name);
        document.head.appendChild(node);
      }
      node.setAttribute("content", value);
    };
    const descriptionNode = document.querySelector('meta[name="description"]');
    if (descriptionNode) descriptionNode.setAttribute("content", productDescription.slice(0, 300));
    let canonicalNode = document.querySelector('link[rel="canonical"]');
    if (!canonicalNode) {
      canonicalNode = document.createElement("link");
      canonicalNode.rel = "canonical";
      document.head.appendChild(canonicalNode);
    }
    canonicalNode.href = productUrl.href;
    setMeta("property", "og:type", "product");
    setMeta("property", "og:title", document.title);
    setMeta("property", "og:description", productDescription.slice(0, 300));
    setMeta("property", "og:url", productUrl.href);
    setMeta("property", "og:image", productImage);
    setMeta("name", "twitter:card", "summary_large_image");
    setMeta("name", "twitter:title", document.title);
    setMeta("name", "twitter:description", productDescription.slice(0, 300));
    setMeta("name", "twitter:image", productImage);
    let productSchema = document.getElementById("product-jsonld");
    if (!productSchema) {
      productSchema = document.createElement("script");
      productSchema.id = "product-jsonld";
      productSchema.type = "application/ld+json";
      document.head.appendChild(productSchema);
    }
    const prices = [Number(product.prices[50]), Number(product.prices[100])].filter((price) => Number.isFinite(price) && price > 0);
    productSchema.textContent = JSON.stringify({
      "@context": "https://schema.org",
      "@type": "Product",
      name: product.name,
      description: productDescription,
      image: [productImage],
      sku: product.id,
      category: product.family,
      brand: { "@type": "Brand", name: "سَجَى" },
      offers: {
        "@type": "AggregateOffer",
        priceCurrency: "EGP",
        lowPrice: Math.min(...prices),
        highPrice: Math.max(...prices),
        offerCount: prices.length,
        availability: Number(product.stock) > 0 ? "https://schema.org/InStock" : "https://schema.org/OutOfStock",
        url: productUrl.href
      }
    });

    const crumbName = document.getElementById("pdp-crumb-name");
    if (crumbName) crumbName.textContent = product.name;

    let currentSize = 100;
    let currentQty = 1;

    const productName = escapeHTML(product.name);
    const productFamily = escapeHTML(product.family);
    const productCategory = encodeURIComponent(String(product.category || ""));
    const productImageSafe = escapeHTML(safeImageUrl(product.image));
    const productBadge = escapeHTML(product.badge);
    const productDescriptionSafe = escapeHTML(product.description);
    const productStorySafe = escapeHTML(product.story);
    const topNotesSafe = escapeHTML(product.pyramid?.top);
    const heartNotesSafe = escapeHTML(product.pyramid?.heart);
    const baseNotesSafe = escapeHTML(product.pyramid?.base);
    const longevityValue = Math.min(100, Math.max(0, Number(product.longevity) || 0));
    const sillageValue = Math.min(100, Math.max(0, Number(product.sillage) || 0));

    pdpRoot.innerHTML = `
      <div class="pdp-layout">
        <div class="pdp-gallery">
          <div class="pdp-main-frame">
            <img src="${productImageSafe}" alt="زجاجة عطر ${productName}" width="800" height="900" />
            ${product.badge ? `<span class="product-badge">${productBadge}</span>` : ""}
          </div>
        </div>

        <div class="pdp-info">
          <a href="shop.html?category=${productCategory}" class="pdp-family">${productFamily}</a>
          <h1 class="pdp-title">${productName}</h1>
          <p class="pdp-price" id="pdp-price">${formatPrice(product.prices[currentSize])}</p>
          <p class="pdp-desc">${productDescriptionSafe}</p>
          <p class="pdp-story">${productStorySafe}</p>

          <div class="pdp-control-block">
            <span class="pdp-control-label">اختر الحجم</span>
            <div class="size-row">
              <button type="button" class="size-pill ${currentSize === 50 ? "is-selected" : ""}" data-pdp-size="50">50 مل — ${formatPrice(product.prices[50])}</button>
              <button type="button" class="size-pill ${currentSize === 100 ? "is-selected" : ""}" data-pdp-size="100">100 مل — ${formatPrice(product.prices[100])}</button>
            </div>
          </div>

          <div class="pdp-actions">
            <div class="qty-control qty-control-lg" aria-label="الكمية">
              <button type="button" id="pdp-qty-minus" aria-label="إنقاص الكمية">−</button>
              <span id="pdp-qty-val">1</span>
              <button type="button" id="pdp-qty-plus" aria-label="زيادة الكمية">+</button>
            </div>
            <button type="button" class="btn btn-primary btn-full" id="pdp-add-btn">
              أضف إلى السلة — ${formatPrice(product.prices[currentSize])}
            </button>
          </div>

          <div class="pdp-specs">
            <div class="pdp-spec-head">الهرم العطري</div>
            <div class="pdp-notes-list">
              <div><strong>المقدمة</strong><span>${topNotesSafe}</span></div>
              <div><strong>القلب</strong><span>${heartNotesSafe}</span></div>
              <div><strong>القاعدة</strong><span>${baseNotesSafe}</span></div>
            </div>
          </div>

          <div class="meter-grid pdp-meters">
            <div>
              <div class="meter-label"><span>الثبات</span><span>${longevityValue}%</span></div>
              <div class="meter-track"><div class="meter-fill" style="width: ${longevityValue}%"></div></div>
            </div>
            <div>
              <div class="meter-label"><span>الفوحان</span><span>${sillageValue}%</span></div>
              <div class="meter-track"><div class="meter-fill" style="width: ${sillageValue}%"></div></div>
            </div>
          </div>

          <ul class="pdp-assurances">
            <li>تركيز Parfum 28% مع عيّنة مجانية لتجربة العطر قبل فتح الغلاف الأصلي.</li>
            <li>شحن مجاني للطلبات فوق ${formatPrice(FREE_SHIPPING_THRESHOLD)} داخل مصر.</li>
            <li>إمكانية الاستبدال خلال 14 يوماً.</li>
          </ul>
        </div>
      </div>
    `;

    const priceEl = document.getElementById("pdp-price");
    const addBtn = document.getElementById("pdp-add-btn");
    const qtyVal = document.getElementById("pdp-qty-val");

    function syncPdpPrice() {
      priceEl.textContent = formatPrice(product.prices[currentSize]);
      addBtn.textContent = `أضف إلى السلة — ${formatPrice(product.prices[currentSize] * currentQty)}`;
    }

    pdpRoot.querySelectorAll("[data-pdp-size]").forEach((btn) => {
      btn.addEventListener("click", () => {
        currentSize = Number(btn.dataset.pdpSize);
        pdpRoot.querySelectorAll("[data-pdp-size]").forEach((b) =>
          b.classList.toggle("is-selected", Number(b.dataset.pdpSize) === currentSize)
        );
        syncPdpPrice();
      });
    });

    document.getElementById("pdp-qty-minus").addEventListener("click", () => {
      currentQty = Math.max(1, currentQty - 1);
      qtyVal.textContent = String(currentQty);
      syncPdpPrice();
    });

    document.getElementById("pdp-qty-plus").addEventListener("click", () => {
      currentQty = Math.min(10, currentQty + 1);
      qtyVal.textContent = String(currentQty);
      syncPdpPrice();
    });

    addBtn.addEventListener("click", () => {
      addToCart(product.id, currentSize, currentQty);
      openCart();
    });

    const relatedGrid = document.getElementById("related-grid");
    if (relatedGrid) {
      const related = PRODUCTS.filter((p) => p.id !== product.id).slice(0, 3);
      relatedGrid.innerHTML = related.map(productCardHTML).join("");
    }

    // Reviews
    const revSummary = document.getElementById("reviews-summary");
    const revList = document.getElementById("reviews-list");
    const revForm = document.getElementById("review-form");
    const revFb = document.getElementById("review-feedback");

    const reviewAccess = document.getElementById("review-access-message");
    const escapeReviewText = escapeHTML;

    async function loadReviews() {
      if (!revList || !revSummary) return;
      try {
        const res = await fetch(`/api/products/${encodeURIComponent(product.id)}/reviews`);
        const data = await res.json();
        const list = data.reviews || [];
        revSummary.textContent = list.length
          ? `متوسط التقييم: ${data.average} / 5 (${data.count} تقييم)`
          : "لا توجد تقييمات بعد.";
        revList.innerHTML = list.map((r) => `
          <article class="review-card">
            <div class="review-card-head">
              <div>
                <strong>${escapeReviewText(r.author)}</strong>
                ${r.verifiedPurchase ? '<span class="verified-purchase">مشتري موثّق</span>' : ""}
              </div>
              <span class="review-stars">${"★".repeat(r.rating)}${"☆".repeat(5 - r.rating)}</span>
            </div>
            <p>${escapeReviewText(r.comment)}</p>
          </article>
        `).join("");
        if (revForm) revForm.hidden = !data.canReview;
        if (reviewAccess) {
          reviewAccess.hidden = Boolean(data.canReview);
          reviewAccess.innerHTML = data.canReview ? "" : `
            <p>${escapeReviewText(data.reviewMessage || "التقييم متاح فقط للعملاء الذين استلموا هذا العطر.")}</p>
            ${data.reviewMessage && data.reviewMessage.includes("سجّل الدخول")
              ? '<a class="btn btn-primary" href="account.html">تسجيل الدخول</a>'
              : '<a class="btn btn-ghost" href="account.html">حسابي وطلباتي</a>'}
          `;
        }
      } catch {
        revSummary.textContent = "تعذّر تحميل التقييمات حالياً.";
      }
    }

    if (revForm) {
      revForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        revFb.textContent = "";
        const res = await fetch(`/api/products/${encodeURIComponent(product.id)}/reviews`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            rating: Number(revForm.rating.value),
            comment: revForm.comment.value
          })
        });
        const data = await res.json();
        if (!res.ok) {
          revFb.textContent = data.error || "تعذّر إرسال التقييم.";
          revFb.className = "form-feedback is-error";
          return;
        }
        revFb.textContent = "شكراً لك! تم اعتماد تقييمك كمشتري موثّق.";
        revFb.className = "form-feedback is-success";
        revForm.reset();
        await loadReviews();
      });
    }
    loadReviews();
  }

  /* ================= Cart Drawer ================= */
  const cartOpenBtn = document.getElementById("cart-open-btn");
  const cartCloseBtn = document.getElementById("cart-close-btn");
  const cartDrawer = document.getElementById("cart-drawer");
  const cartBackdrop = document.getElementById("cart-backdrop");
  const cartCount = document.getElementById("cart-count");
  const cartItems = document.getElementById("cart-items");
  const cartSubtotal = document.getElementById("cart-subtotal");
  const cartFooter = document.getElementById("cart-footer");
  const shippingText = document.getElementById("shipping-text");
  const shippingProgress = document.getElementById("shipping-progress");
  const checkoutBtn = document.getElementById("checkout-btn");

  function addToCart(productId, size, qty = 1) {
    const existing = cart.find((i) => i.id === productId && i.size === size);
    if (existing) existing.qty += qty;
    else cart.push({ id: productId, size, qty });
    saveCart();
    renderCart();
    if (cartCount) {
      cartCount.classList.add("is-bumped");
      setTimeout(() => cartCount.classList.remove("is-bumped"), 220);
    }
    const p = findProduct(productId);
    if (p) showToast(`أُضيف «${p.name} (${size} مل)» إلى السلة`);
  }

  function updateQty(productId, size, delta) {
    const item = cart.find((i) => i.id === productId && i.size === size);
    if (!item) return;
    item.qty += delta;
    if (item.qty <= 0) {
      cart = cart.filter((i) => !(i.id === productId && i.size === size));
    }
    saveCart();
    renderCart();
  }

  function removeItem(productId, size) {
    cart = cart.filter((i) => !(i.id === productId && i.size === size));
    saveCart();
    renderCart();
  }

  function renderCart() {
    if (!cartCount || !cartItems) return;
    const totalQty = cart.reduce((sum, i) => sum + i.qty, 0);
    cartCount.textContent = String(totalQty);

    const subtotal = cart.reduce((sum, i) => {
      const p = findProduct(i.id);
      return sum + (p ? p.prices[i.size] * i.qty : 0);
    }, 0);

    if (cartSubtotal) cartSubtotal.textContent = formatPrice(subtotal);

    const remaining = Math.max(0, FREE_SHIPPING_THRESHOLD - subtotal);
    const pct = Math.min(100, Math.round((subtotal / FREE_SHIPPING_THRESHOLD) * 100));
    if (shippingProgress) shippingProgress.style.width = `${pct}%`;
    if (shippingText) {
      shippingText.textContent =
        remaining === 0
          ? "طلبك مؤهل للشحن المجاني داخل مصر."
          : `أضف منتجات بقيمة ${formatPrice(remaining)} للحصول على شحن مجاني.`;
    }

    if (cart.length === 0) {
      if (cartFooter) cartFooter.hidden = true;
      cartItems.innerHTML = `
        <div class="cart-empty">
          <p>السلة فارغة حالياً.</p>
          <a href="shop.html" class="btn btn-ghost">استكشف المجموعة</a>
        </div>
      `;
      return;
    }

    if (cartFooter) cartFooter.hidden = false;
    cartItems.innerHTML = cart
      .map((item) => {
        const p = findProduct(item.id);
        if (!p) return "";
        const productId = String(p.id);
        const productIdAttr = escapeHTML(productId);
        const productUrl = `product.html?id=${encodeURIComponent(productId)}`;
        const productName = escapeHTML(p.name);
        const productFamily = escapeHTML(p.family);
        const productImage = escapeHTML(safeImageUrl(p.image));
        const itemIdAttr = escapeHTML(item.id);
        const size = Number(item.size) || 100;
        const qty = Math.max(1, Number(item.qty) || 1);
        const linePrice = p.prices[size] * qty;
        return `
          <div class="cart-item">
            <a href="${productUrl}">
              <img src="${productImage}" alt="${productName}" width="74" height="74" />
            </a>
            <div>
              <div class="cart-item-top">
                <h3 class="cart-item-name"><a href="${productUrl}">${productName}</a></h3>
                <button type="button" class="remove-btn" data-remove="${itemIdAttr}" data-size="${size}">حذف</button>
              </div>
              <p class="cart-item-size">الحجم: ${size} مل</p>
              <div class="cart-item-bottom">
                <div class="qty-control" aria-label="الكمية">
                  <button type="button" data-qty-delta="-1" data-id="${itemIdAttr}" data-size="${size}" aria-label="إنقاص الكمية">−</button>
                  <span>${qty}</span>
                  <button type="button" data-qty-delta="1" data-id="${itemIdAttr}" data-size="${size}" aria-label="زيادة الكمية">+</button>
                </div>
                <span class="cart-item-price">${formatPrice(linePrice)}</span>
              </div>
            </div>
          </div>
        `;
      })
      .join("");;
  }

  function setPageInert(on) {
    document.querySelectorAll("header, main, footer").forEach((el) => (el.inert = on));
  }

  function openCart() {
    if (!cartDrawer || !cartBackdrop) return;
    cartBackdrop.hidden = false;
    cartDrawer.hidden = false;
    setPageInert(true);
    cartCloseBtn?.focus();
    if (cartOpenBtn) cartOpenBtn.setAttribute("aria-expanded", "true");
    document.body.style.overflow = "hidden";
    requestAnimationFrame(() => {
      cartBackdrop.classList.add("is-open");
      cartDrawer.classList.add("is-open");
    });
  }

  function closeCart() {
    if (!cartDrawer || !cartBackdrop) return;
    cartBackdrop.classList.remove("is-open");
    cartDrawer.classList.remove("is-open");
    if (cartOpenBtn) cartOpenBtn.setAttribute("aria-expanded", "false");
    document.body.style.overflow = "";
    setPageInert(false);
    cartOpenBtn?.focus();
    setTimeout(() => {
      cartBackdrop.hidden = true;
      cartDrawer.hidden = true;
    }, 300);
  }

  /* ================= Global Events ================= */
  document.addEventListener("click", (e) => {
    const sizeBtn = e.target.closest("[data-size][data-product]");
    if (sizeBtn) {
      const id = sizeBtn.dataset.product;
      const size = Number(sizeBtn.dataset.size);
      selectedSizes[id] = size;
      const card = sizeBtn.closest(".product-card");
      card.querySelectorAll(".size-pill").forEach((b) =>
        b.classList.toggle("is-selected", Number(b.dataset.size) === size)
      );
      const priceEl = card.querySelector(`[data-price-for="${id}"]`);
      if (priceEl) priceEl.textContent = formatPrice(findProduct(id).prices[size]);
      return;
    }

    const addBtn = e.target.closest("[data-add]");
    if (addBtn) {
      const id = addBtn.dataset.add;
      addToCart(id, selectedSizes[id] || 100);
      return;
    }

    const wishBtn = e.target.closest("[data-wish]");
    if (wishBtn) {
      toggleWishlist(wishBtn.dataset.wish);
      return;
    }

    const qtyBtn = e.target.closest("[data-qty-delta]");
    if (qtyBtn) {
      updateQty(qtyBtn.dataset.id, Number(qtyBtn.dataset.size), Number(qtyBtn.dataset.qtyDelta));
      return;
    }

    const removeBtn = e.target.closest("[data-remove]");
    if (removeBtn) {
      removeItem(removeBtn.dataset.remove, Number(removeBtn.dataset.size));
    }
  });

  if (cartOpenBtn) cartOpenBtn.addEventListener("click", openCart);
  if (cartCloseBtn) cartCloseBtn.addEventListener("click", closeCart);
  if (cartBackdrop) cartBackdrop.addEventListener("click", closeCart);

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && cartDrawer && !cartDrawer.hidden) closeCart();
  });

  if (checkoutBtn) {
    checkoutBtn.addEventListener("click", () => {
      if (cart.length === 0) return;
      window.location.href = "checkout.html";
    });
  }

  const newsletterForm = document.getElementById("newsletter-form");
  if (newsletterForm) {
    newsletterForm.addEventListener("submit", async (e) => {
      e.preventDefault();
      const email = document.getElementById("newsletter-email");
      const feedback = document.getElementById("newsletter-feedback");
      const val = email.value.trim();
      if (!val || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(val)) {
        feedback.textContent = "اكتب بريداً إلكترونياً صحيحاً للاشتراك.";
        feedback.className = "form-feedback is-error";
        return;
      }
      try {
        const res = await fetch("/api/newsletter", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ email: val })
        });
        const data = await res.json();
        if (!res.ok) {
          feedback.textContent = data.error || "تعذّر التسجيل.";
          feedback.className = "form-feedback is-error";
          return;
        }
        feedback.textContent = data.message || "تم تسجيل بريدك بنجاح في القائمة الموسمية.";
        feedback.className = "form-feedback is-success";
        email.value = "";
      } catch {
        feedback.textContent = "تعذّر الاتصال بالسيرفر.";
        feedback.className = "form-feedback is-error";
      }
    });
  }

  /* ================= Checkout (order via WhatsApp) ================= */
  function normalizeDigits(str) {
    return str
      .replace(/[\u0660-\u0669]/g, (d) => String(d.charCodeAt(0) - 0x0660))
      .replace(/[\u06F0-\u06F9]/g, (d) => String(d.charCodeAt(0) - 0x06F0));
  }

  function getSubtotal() {
    return cart.reduce((sum, i) => {
      const p = findProduct(i.id);
      return sum + (p ? p.prices[i.size] * i.qty : 0);
    }, 0);
  }

  function getShipping(sub) {
    return sub === 0 || sub >= FREE_SHIPPING_THRESHOLD ? 0 : SITE.shippingFee;
  }

  function openCheckout() {
    if (cart.length === 0 || !cartItems || !cartFooter) return;
    const sub = getSubtotal();
    const ship = getShipping(sub);
    cartFooter.hidden = true;
    cartItems.innerHTML = `
      <form class="checkout-form" id="checkout-form" novalidate>
        <h3 class="checkout-title">بيانات التوصيل</h3>
        <label class="field"><span>الاسم الكامل</span><input name="name" autocomplete="name" /></label>
        <label class="field"><span>رقم الموبايل</span><input name="phone" type="tel" inputmode="tel" autocomplete="tel" placeholder="01xxxxxxxxx" /></label>
        <label class="field"><span>المحافظة</span>
          <select name="gov"><option value="">اختر المحافظة</option>${GOVERNORATES.map((g) => `<option value="${g}">${g}</option>`).join("")}</select>
        </label>
        <label class="field"><span>العنوان بالتفصيل</span><textarea name="address" rows="3"></textarea></label>
        <p class="form-feedback is-error" id="checkout-error" role="alert"></p>
        <div class="checkout-summary">
          <div><span>الإجمالي الفرعي</span><strong>${formatPrice(sub)}</strong></div>
          <div><span>الشحن</span><strong>${ship === 0 ? "مجاني" : formatPrice(ship)}</strong></div>
          <div class="checkout-total"><span>الإجمالي</span><strong>${formatPrice(sub + ship)}</strong></div>
        </div>
        <p class="tax-note">الدفع عند الاستلام.</p>
        <button type="submit" class="btn btn-primary btn-full">أرسل الطلب على واتساب</button>
        <button type="button" class="btn btn-ghost btn-full" id="checkout-back">رجوع للسلة</button>
      </form>
    `;
    const form = document.getElementById("checkout-form");
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      submitOrder(form);
    });
    document.getElementById("checkout-back").addEventListener("click", renderCart);
  }

  function submitOrder(form) {
    const errEl = document.getElementById("checkout-error");
    const showErr = (m) => { errEl.textContent = m; };
    const name = form.name.value.trim();
    const phone = normalizeDigits(form.phone.value).replace(/[\s-]/g, "");
    const gov = form.gov.value;
    const address = form.address.value.trim();

    if (name.length < 3) return showErr("اكتب اسمك الكامل.");
    if (!/^01[0125]\d{8}$/.test(phone)) return showErr("اكتب رقم موبايل مصري صحيح، مثال 01xxxxxxxxx.");
    if (!gov) return showErr("اختر المحافظة.");
    if (address.length < 10) return showErr("اكتب العنوان بالتفصيل.");
    if (!SITE.whatsapp) return showErr("استقبال الطلبات غير مفعّل حالياً، حاول لاحقاً.");

    const sub = getSubtotal();
    const ship = getShipping(sub);
    const orderId = String(Math.floor(10000 + Math.random() * 90000));
    const itemLines = cart.map((i) => {
      const p = findProduct(i.id);
      return `- ${p.name} (${i.size} مل) × ${i.qty} = ${formatPrice(p.prices[i.size] * i.qty)}`;
    });
    const msg = [
      `طلب جديد #${orderId}`, "",
      ...itemLines, "",
      `الإجمالي الفرعي: ${formatPrice(sub)}`,
      `الشحن: ${ship === 0 ? "مجاني" : formatPrice(ship)}`,
      `الإجمالي: ${formatPrice(sub + ship)}`, "",
      `الاسم: ${name}`,
      `الموبايل: ${phone}`,
      `المحافظة: ${gov}`,
      `العنوان: ${address}`,
      "طريقة الدفع: الدفع عند الاستلام"
    ].join("\n");
    const url = `https://wa.me/${SITE.whatsapp}?text=${encodeURIComponent(msg)}`;
    window.open(url, "_blank", "noopener");

    cart = [];
    saveCart();
    if (cartCount) cartCount.textContent = "0";
    if (cartFooter) cartFooter.hidden = true;
    if (shippingProgress) shippingProgress.style.width = "100%";
    if (shippingText) shippingText.textContent = "تم تجهيز طلبك.";
    cartItems.innerHTML = `
      <div class="order-confirmation">
        <h3>تم تجهيز طلبك #${orderId}</h3>
        <p>أرسل رسالة واتساب المفتوحة لتأكيد الطلب. سنتواصل معك لتأكيد موعد التوصيل.</p>
        <a class="btn btn-ghost" href="${url}" target="_blank" rel="noopener">فتح واتساب</a>
        <button type="button" class="btn btn-primary" id="continue-shopping-btn">متابعة التصفح</button>
      </div>
    `;
    document.getElementById("continue-shopping-btn").addEventListener("click", () => {
      closeCart();
      renderCart();
    });
  }

  /* ================= Site extras: analytics, contact, WhatsApp button ================= */
  function initSiteExtras() {
    if (SITE.analyticsDomain) {
      const s = document.createElement("script");
      s.defer = true;
      s.dataset.domain = SITE.analyticsDomain;
      s.src = "https://plausible.io/js/script.js";
      document.head.appendChild(s);
    }
    document.querySelectorAll("[data-whatsapp-link]").forEach((a) => {
      if (SITE.whatsapp) { a.href = `https://wa.me/${SITE.whatsapp}`; a.hidden = false; }
      else a.hidden = true;
    });
    document.querySelectorAll("[data-email-link]").forEach((a) => {
      if (SITE.email) { a.href = `mailto:${SITE.email}`; a.textContent = SITE.email; a.hidden = false; }
      else a.hidden = true;
    });
    document.querySelectorAll("[data-shipping-fee]").forEach((el) => {
      el.textContent = formatPrice(SITE.shippingFee);
    });
    document.querySelectorAll("[data-free-threshold]").forEach((el) => {
      el.textContent = formatPrice(FREE_SHIPPING_THRESHOLD);
    });
    if (SITE.whatsapp) {
      const a = document.createElement("a");
      a.className = "wa-float";
      a.href = `https://wa.me/${SITE.whatsapp}`;
      a.target = "_blank";
      a.rel = "noopener";
      a.textContent = "واتساب";
      document.body.appendChild(a);
    }
  }

  /* ================= Scroll reveals ================= */
  function initReveals() {
    document.documentElement.classList.add("js-motion");
    document.querySelectorAll(".section, .page-head, .family-card").forEach((el) => {
      if (!el.hasAttribute("data-reveal")) el.setAttribute("data-reveal", "");
    });
    document.querySelectorAll(".product-grid, .family-grid").forEach((grid) => {
      [...grid.children].forEach((child, i) => {
        child.style.setProperty("--delay", `${Math.min(i * 60, 400)}ms`);
      });
    });
    const targets = document.querySelectorAll("[data-reveal]:not(.is-in)");
    if (!("IntersectionObserver" in window)) {
      targets.forEach((el) => el.classList.add("is-in"));
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) return;
          entry.target.classList.add("is-in");
          io.unobserve(entry.target);
        });
      },
      { threshold: 0.12, rootMargin: "0px 0px -40px 0px" }
    );
    targets.forEach((el) => io.observe(el));
  }

  function applySettings(s) {
    if (!s || typeof s !== "object") return;
    if (s.brand_name) {
      document.querySelectorAll(".brand-name").forEach((el) => (el.textContent = s.brand_name));
    }
    if (s.brand_sub) {
      document.querySelectorAll(".brand-sub").forEach((el) => (el.textContent = s.brand_sub));
    }
    if (s.footer_tagline) {
      document.querySelectorAll(".footer-brand p").forEach((el) => (el.textContent = s.footer_tagline));
    }
    if (s.free_shipping_threshold !== undefined && s.free_shipping_threshold !== "") {
      FREE_SHIPPING_THRESHOLD = Number(s.free_shipping_threshold) || 0;
    }
    if (s.shipping_fee !== undefined && s.shipping_fee !== "") {
      SITE.shippingFee = Number(s.shipping_fee) || 0;
    }
    if (typeof s.whatsapp === "string") SITE.whatsapp = s.whatsapp.trim();
    if (typeof s.email === "string") SITE.email = s.email.trim();

    const heroNote = document.querySelector(".hero-note");
    if (heroNote && s.hero_note) heroNote.textContent = s.hero_note;
    const heroTitle = document.querySelector(".hero-title");
    if (heroTitle && s.hero_title) heroTitle.textContent = s.hero_title;
    const heroDesc = document.querySelector(".hero-desc");
    if (heroDesc && s.hero_desc) heroDesc.textContent = s.hero_desc;
    const heroImg = document.querySelector(".hero-frame img");
    if (heroImg && s.hero_image) heroImg.src = s.hero_image;

    if (s.announcement) {
      let bar = document.getElementById("site-announcement");
      if (!bar) {
        bar = document.createElement("div");
        bar.id = "site-announcement";
        bar.style.cssText = "background:var(--ink);color:var(--surface);text-align:center;padding:8px 16px;font-size:0.86rem;";
        document.body.prepend(bar);
      }
      bar.textContent = s.announcement;
    }
  }

  function initMobileMenu() {
    const header = document.querySelector(".site-header");
    const nav = header && header.querySelector(".main-nav");
    const actions = header && header.querySelector(".header-actions");
    if (!header || !nav || !actions || header.querySelector(".mobile-menu-btn")) return;

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "mobile-menu-btn";
    btn.setAttribute("aria-label", "فتح القائمة");
    btn.setAttribute("aria-expanded", "false");
    btn.innerHTML = `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><line x1="3" y1="6" x2="21" y2="6"></line><line x1="3" y1="12" x2="21" y2="12"></line><line x1="3" y1="18" x2="21" y2="18"></line></svg>`;
    actions.appendChild(btn);

    const panel = document.createElement("nav");
    panel.className = "mobile-nav-panel";
    panel.setAttribute("aria-label", "قائمة الموبايل");
    panel.innerHTML = nav.innerHTML;
    header.appendChild(panel);

    btn.addEventListener("click", () => {
      const open = panel.classList.toggle("is-open");
      btn.setAttribute("aria-expanded", String(open));
    });
  }

  function renderRecentlyViewed(currentId) {
    recordRecentlyViewed(currentId);
    const others = loadList("saja_recent_v1")
      .filter((id) => id !== currentId)
      .map(findProduct)
      .filter(Boolean)
      .slice(0, 3);
    if (!others.length) return;
    const anchor = document.getElementById("reviews-section");
    if (!anchor || document.getElementById("recent-section")) return;
    const sec = document.createElement("section");
    sec.id = "recent-section";
    sec.className = "recent-section";
    sec.innerHTML = `
      <div class="container">
        <h2 class="section-title" style="margin-bottom:18px;">شوهد مؤخراً</h2>
        <div class="recent-grid">
          ${others.map((p) => {
            const id = encodeURIComponent(String(p.id));
            const name = escapeHTML(p.name);
            const family = escapeHTML(p.family);
            const image = escapeHTML(safeImageUrl(p.image));
            return `
              <a class="recent-card" href="product.html?id=${id}">
                <img src="${image}" alt="${name}" width="64" height="64" />
                <div><strong>${name}</strong><span>${family} — ${formatPrice(p.prices[100])}</span></div>
              </a>`;
          }).join("")}
        </div>
      </div>`;
    anchor.after(sec);
  }

  function initQuizPage() {
    const root = document.getElementById("quiz-root");
    if (!root) return;
    const STEPS = [
      {
        q: "متى تفضّل ارتداء عطرك غالباً؟",
        key: "mood",
        opts: [
          ["evening", "المساء والمناسبات", "حضور دافئ وعميق يدوم طويلاً"],
          ["day", "الصباح والعمل", "نفحة صافية ومشرقة طوال اليوم"]
        ]
      },
      {
        q: "ما العائلة العطرية الأقرب لذوقك؟",
        key: "category",
        opts: [
          ["oud", "عود وعنبر شرقي", "زعفران، عود مدخّن، عنبر ذهبي"],
          ["floral", "زهري هادئ", "ياسمين، ورد دمشقي، مسك أبيض"],
          ["citrus", "حمضي ومنعش", "برغموت، شاي أخضر، نجيل الهند"],
          ["woody", "خشبي جاف", "أرز مدخّن، ورق تين، صندل"]
        ]
      },
      {
        q: "ما قوة الثبات والفوحان المطلوبة؟",
        key: "strength",
        opts: [
          ["strong", "قوي ولافت", "أثر واضح طوال السهرة"],
          ["balanced", "متزن وهادئ", "قريب من البشرة وراقٍ"]
        ]
      }
    ];
    let step = 0;
    const answers = {};

    function pickProduct() {
      let pool = PRODUCTS.filter((p) => p.category === answers.category);
      if (!pool.length) pool = [...PRODUCTS];
      pool.sort((a, b) =>
        answers.strength === "strong"
          ? b.longevity + b.sillage - (a.longevity + a.sillage)
          : a.sillage - b.sillage
      );
      return pool[0];
    }

    function render() {
      if (step < STEPS.length) {
        const s = STEPS[step];
        const pct = Math.round(((step + 1) / STEPS.length) * 100);
        root.innerHTML = `
          <div class="quiz-progress"><div style="width:${pct}%"></div></div>
          <p class="quiz-step-label">السؤال ${step + 1} من ${STEPS.length}</p>
          <h2 class="quiz-question">${s.q}</h2>
          <div class="quiz-options">
            ${s.opts.map(([v, title, sub]) => `<button type="button" class="quiz-opt" data-ans="${v}"><strong>${title}</strong><span>${sub}</span></button>`).join("")}
          </div>`;
        root.querySelectorAll("[data-ans]").forEach((b) =>
          b.addEventListener("click", () => {
            answers[s.key] = b.dataset.ans;
            step += 1;
            render();
          })
        );
        return;
      }
      const p = pickProduct();
      const quizProductId = encodeURIComponent(String(p.id));
      const quizProductName = escapeHTML(p.name);
      const quizProductImage = escapeHTML(safeImageUrl(p.image));
      const quizProductFamily = escapeHTML(p.family);
      const quizProductDescription = escapeHTML(p.description);
      root.innerHTML = `
        <div class="quiz-result">
          <img src="${quizProductImage}" alt="${quizProductName}" />
          <div>
            <p class="quiz-step-label">ترشيح دار سَجَى لك</p>
            <h2 class="quiz-question" style="margin-bottom:8px;">${quizProductName}</h2>
            <p style="color:var(--accent); font-weight:500; margin:0 0 12px;">${quizProductFamily} — ${formatPrice(p.prices[100])}</p>
            <p style="color:var(--ink-muted); margin:0 0 20px;">${quizProductDescription}</p>
            <div style="display:flex; gap:10px; flex-wrap:wrap;">
              <a href="product.html?id=${quizProductId}" class="btn btn-primary">عرض صفحة العطر</a>
              <button type="button" class="btn btn-ghost" data-add="${quizProductId}">أضف للسلة</button>
              <button type="button" class="btn btn-ghost" id="quiz-restart">إعادة الاختبار</button>
            </div>
          </div>
        </div>`;
      document.getElementById("quiz-restart").addEventListener("click", () => {
        step = 0;
        render();
      });
    }
    render();
  }

  // Account navigation is managed centrally by account-nav.js.

  // Boot (sync live catalog and site settings from backend API if running)
  async function boot() {
    try {
      const [prodRes, setRes] = await Promise.all([
        fetch("/api/products"),
        fetch("/api/settings")
      ]);
      if (prodRes.ok) {
        const data = await prodRes.json();
        if (Array.isArray(data.products) && data.products.length > 0) {
          PRODUCTS = data.products.map((p) => ({
            ...p,
            prices: { 50: Number(p.prices["50"]), 100: Number(p.prices["100"]) }
          }));
          selectedSizes = Object.fromEntries(PRODUCTS.map((p) => [p.id, selectedSizes[p.id] || 100]));
        }
      }
      if (setRes.ok) {
        const sData = await setRes.json();
        applySettings(sData.settings);
      }
    } catch {
      // Static fallback when opened without backend server
    }
    renderCart();
    initMobileMenu();
    initHomePage();
    initShopPage();
    initProductPage();
    initQuizPage();
    if (document.getElementById("pdp-root")) {
      const pid = new URLSearchParams(window.location.search).get("id") || "saja-oud";
      renderRecentlyViewed(pid);
    }
    initReveals();
    initSiteExtras();
  }
  boot();
})();
