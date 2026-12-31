import nvidiaMark from "../assets/brands/nvidia.svg";
import nvidiaFull from "../assets/brands/nvidia-full.svg";
import geforceLogo from "../assets/brands/geforce.svg";
import amdMark from "../assets/brands/amd.svg";
import amdFull from "../assets/brands/amd-full.svg";
import amdRyzen from "../assets/brands/amd-ryzen.svg";
import amdRadeon from "../assets/brands/amd-radeon.svg";
import intelMark from "../assets/brands/intel.svg";
import intelFull from "../assets/brands/intel-full.svg";
import intelCoreDark from "../assets/brands/intel-core-dark.svg";
import intelArc from "../assets/brands/intel-arc-black.svg";
import intelXeon from "../assets/brands/intel-xeon.svg";
import asusFull from "../assets/brands/asus-full.svg";
import rogMark from "../assets/brands/republicofgamers.svg";
import msiFull from "../assets/brands/msi-full.svg";
import msiMark from "../assets/brands/msi.svg";
import gigabyteLogo from "../assets/brands/gigabyte.svg";
import asrockLogo from "../assets/brands/asrock.svg";
import corsairFull from "../assets/brands/corsair-full.svg";
import corsairMark from "../assets/brands/corsair.svg";
import kingstonLogo from "../assets/brands/kingstontechnology.svg";
import hyperxLogo from "../assets/brands/hyperx.svg";
import samsungFull from "../assets/brands/samsung-full.svg";
import skhynixLogo from "../assets/brands/skhynix.svg";
import micronLogo from "../assets/brands/micron.svg";
import wdFull from "../assets/brands/wd-full.svg";
import wdMark from "../assets/brands/westerndigital.svg";
import seagateFull from "../assets/brands/seagate-full.svg";
import seagateMark from "../assets/brands/seagate.svg";
import sandiskLogo from "../assets/brands/sandisk.svg";
import kioxiaLogo from "../assets/brands/kioxia.svg";
import adataLogo from "../assets/brands/adata.svg";
import lexarLogo from "../assets/brands/lexar.svg";
import patriotLogo from "../assets/brands/patriot.svg";
import toshibaLogo from "../assets/brands/toshiba.svg";
import realtekLogo from "../assets/brands/realtek.svg";
import creativeLogo from "../assets/brands/creative.svg";
import dolbyLogo from "../assets/brands/dolby.svg";
import evgaLogo from "../assets/brands/evga.svg";
import biostarLogo from "../assets/brands/biostar.svg";
import nzxtLogo from "../assets/brands/nzxt.svg";
import dellLogo from "../assets/brands/dell.svg";
import alienwareLogo from "../assets/brands/alienware.svg";
import hpLogo from "../assets/brands/hp.svg";
import lenovoLogo from "../assets/brands/lenovo.svg";
import acerLogo from "../assets/brands/acer.svg";
import razerLogo from "../assets/brands/razer.svg";
import frameworkLogo from "../assets/brands/framework.svg";
import supermicroLogo from "../assets/brands/supermicro.svg";
import appleLogo from "../assets/brands/apple.svg";
import qualcommLogo from "../assets/brands/qualcomm.svg";
import broadcomLogo from "../assets/brands/broadcom.svg";
import mediatekLogo from "../assets/brands/mediatek.svg";
import lgLogo from "../assets/brands/lg.svg";
import sonyLogo from "../assets/brands/sony.svg";
import benqLogo from "../assets/brands/benq.svg";
import logitechLogo from "../assets/brands/logitech.svg";
import steelseriesLogo from "../assets/brands/steelseries.svg";
import seasonicLogo from "../assets/brands/seasonic.svg";
import coolermasterLogo from "../assets/brands/coolermaster.svg";
import thermaltakeLogo from "../assets/brands/thermaltake.svg";
import bequietLogo from "../assets/brands/bequiet.svg";
import windowsLogo from "../assets/brands/windows.svg";

export type LogoMode = "mono" | "color" | "color-dark-text";

export type ResolvedBrand = {
  id: string;
  brand: string;
  subProduct?: string;
  tierTag?: string;
  logo: string | null;
  logoMode: LogoMode;
  secondaryLogo?: string | null;
  secondaryMode?: LogoMode;
  accentHex: string;
  wordmarkFallback?: string;
};

function detectCpuSubProduct(lo: string): { subProduct?: string; tierTag?: string; logo?: string; mode?: LogoMode } {
  if (lo.includes("core") && lo.includes("ultra")) {
    const m = lo.match(/ultra\s*([3579])/i);
    return {
      subProduct: m ? `CORE ULTRA ${m[1]}` : "CORE ULTRA",
      tierTag: m ? `ULTRA ${m[1]}` : "ULTRA",
      logo: intelCoreDark,
      mode: "color",
    };
  }
  const coreI = lo.match(/i([3579])(?:-|\s|$)/i);
  if (lo.includes("core") && coreI) {
    return {
      subProduct: `CORE i${coreI[1]}`,
      tierTag: `i${coreI[1]}`,
      logo: intelCoreDark,
      mode: "color",
    };
  }
  if (lo.includes("xeon")) {
    return { subProduct: "XEON", tierTag: "WORKSTATION", logo: intelXeon, mode: "color" };
  }
  if (lo.includes("pentium")) return { subProduct: "PENTIUM", logo: intelFull, mode: "color" };
  if (lo.includes("celeron")) return { subProduct: "CELERON", logo: intelFull, mode: "color" };
  if (lo.includes("threadripper")) {
    return {
      subProduct: "RYZEN THREADRIPPER",
      tierTag: lo.includes("pro") ? "PRO" : "HEDT",
      logo: amdRyzen,
      mode: "mono",
    };
  }
  if (lo.includes("ryzen")) {
    const r = lo.match(/ryzen\s*(?:ai\s*)?([3579])/i);
    const x3d = lo.includes("x3d") ? "3D V-CACHE" : lo.includes("ai") ? "RYZEN AI" : undefined;
    return {
      subProduct: r ? `RYZEN ${r[1]}` : "RYZEN",
      tierTag: x3d,
      logo: amdRyzen,
      mode: "mono",
    };
  }
  if (lo.includes("epyc")) return { subProduct: "EPYC", tierTag: "SERVER", logo: amdFull, mode: "mono" };
  if (lo.includes("athlon")) return { subProduct: "ATHLON", logo: amdFull, mode: "mono" };
  return {};
}

function detectGpuSubProduct(lo: string): { subProduct?: string; tierTag?: string; logo?: string; mode?: LogoMode; secondary?: string; secondaryMode?: LogoMode } {
  if (lo.includes("nvidia") || lo.includes("geforce") || lo.includes("rtx") || lo.includes("gtx") || lo.includes("quadro")) {
    if (lo.includes("geforce") && lo.includes("rtx")) {
      return {
        subProduct: "GEFORCE RTX",
        tierTag: "RTX",
        logo: geforceLogo,
        mode: "color",
        secondary: nvidiaMark,
        secondaryMode: "mono",
      };
    }
    if (lo.includes("rtx")) {
      return {
        subProduct: "NVIDIA RTX",
        tierTag: "RTX",
        logo: nvidiaFull,
        mode: "mono",
        secondary: nvidiaMark,
        secondaryMode: "mono",
      };
    }
    if (lo.includes("gtx")) {
      return {
        subProduct: "GEFORCE GTX",
        tierTag: "GTX",
        logo: geforceLogo,
        mode: "color",
        secondary: nvidiaMark,
        secondaryMode: "mono",
      };
    }
    if (lo.includes("quadro")) {
      return {
        subProduct: "QUADRO",
        tierTag: "PRO",
        logo: nvidiaFull,
        mode: "mono",
      };
    }
    return {
      subProduct: lo.includes("geforce") ? "GEFORCE" : "GRAPHICS",
      logo: geforceLogo,
      mode: "color",
      secondary: nvidiaMark,
      secondaryMode: "mono",
    };
  }
  if (lo.includes("radeon") || lo.includes("amd") || lo.includes("ati")) {
    const isRx = /\brx\b/i.test(lo);
    const isPro = /\bpro\b/i.test(lo);
    return {
      subProduct: isRx ? "RADEON RX" : isPro ? "RADEON PRO" : "RADEON",
      tierTag: isRx ? "RX" : isPro ? "PRO" : undefined,
      logo: amdRadeon,
      mode: "mono",
      secondary: amdMark,
      secondaryMode: "mono",
    };
  }
  if (lo.includes("arc")) {
    return {
      subProduct: "INTEL ARC",
      tierTag: "ARC",
      logo: intelArc,
      mode: "mono",
      secondary: intelMark,
      secondaryMode: "mono",
    };
  }
  if (lo.includes("iris")) {
    return {
      subProduct: "IRIS Xe GRAPHICS",
      tierTag: "Xe",
      logo: intelFull,
      mode: "color",
    };
  }
  if (lo.includes("uhd")) {
    return { subProduct: "UHD GRAPHICS", tierTag: "UHD", logo: intelFull, mode: "color" };
  }
  if (lo.includes("hd graphics") || lo.includes("intel")) {
    return { subProduct: "HD GRAPHICS", tierTag: "iGPU", logo: intelFull, mode: "color" };
  }
  return {};
}

export function resolveHardwareBrand(
  rawText: string,
  kind?: "cpu" | "gpu" | "ram" | "ssd" | "mobo" | "audio" | "network" | "display" | "psu" | "generic",
): ResolvedBrand {
  const text = rawText || "";
  const lo = text.toLowerCase();

  // GPU & CPU specific sub-product detection first
  if (kind === "gpu") {
    const g = detectGpuSubProduct(lo);
    if (lo.includes("nvidia") || lo.includes("geforce") || lo.includes("rtx") || lo.includes("gtx") || lo.includes("quadro")) {
      return {
        id: "nvidia",
        brand: "NVIDIA",
        subProduct: g.subProduct,
        tierTag: g.tierTag,
        logo: g.logo ?? nvidiaFull,
        logoMode: g.mode ?? "mono",
        secondaryLogo: g.secondary ?? nvidiaMark,
        secondaryMode: g.secondaryMode ?? "mono",
        accentHex: "#76B900",
      };
    }
    if (lo.includes("amd") || lo.includes("radeon")) {
      return {
        id: "amd-gpu",
        brand: "AMD",
        subProduct: g.subProduct,
        tierTag: g.tierTag,
        logo: g.logo ?? amdRadeon,
        logoMode: g.mode ?? "mono",
        secondaryLogo: g.secondary ?? amdMark,
        secondaryMode: g.secondaryMode ?? "mono",
        accentHex: "#ED1C24",
      };
    }
    if (lo.includes("intel") || lo.includes("arc") || lo.includes("iris") || lo.includes("hd graphics") || lo.includes("uhd")) {
      return {
        id: "intel-gpu",
        brand: "Intel",
        subProduct: g.subProduct,
        tierTag: g.tierTag,
        logo: g.logo ?? intelFull,
        logoMode: g.mode ?? "color",
        secondaryLogo: g.secondary ?? intelMark,
        secondaryMode: g.secondaryMode ?? "mono",
        accentHex: "#0095D5",
      };
    }
  }

  if (kind === "cpu") {
    const c = detectCpuSubProduct(lo);
    if (lo.includes("intel") || lo.includes("core") || lo.includes("xeon") || lo.includes("pentium") || lo.includes("celeron")) {
      return {
        id: "intel-cpu",
        brand: "Intel",
        subProduct: c.subProduct,
        tierTag: c.tierTag,
        logo: c.logo ?? intelFull,
        logoMode: c.mode ?? "color",
        secondaryLogo: intelMark,
        secondaryMode: "mono",
        accentHex: "#0095D5",
      };
    }
    if (lo.includes("amd") || lo.includes("ryzen") || lo.includes("epyc") || lo.includes("threadripper") || lo.includes("athlon")) {
      return {
        id: "amd-cpu",
        brand: "AMD",
        subProduct: c.subProduct,
        tierTag: c.tierTag,
        logo: c.logo ?? amdFull,
        logoMode: c.mode ?? "mono",
        secondaryLogo: amdMark,
        secondaryMode: "mono",
        accentHex: "#F26522",
      };
    }
    if (lo.includes("qualcomm") || lo.includes("snapdragon")) {
      return {
        id: "qualcomm",
        brand: "Qualcomm",
        subProduct: lo.includes("snapdragon") ? "SNAPDRAGON" : undefined,
        logo: qualcommLogo,
        logoMode: "mono",
        accentHex: "#3253DC",
      };
    }
    if (lo.includes("apple")) {
      return {
        id: "apple",
        brand: "Apple",
        subProduct: "APPLE SILICON",
        logo: appleLogo,
        logoMode: "mono",
        accentHex: "#A3AAAE",
      };
    }
  }

  // Motherboard / OEM sub-brands
  if (lo.includes("rog") || lo.includes("republic of gamers") || lo.includes("maximus") || lo.includes("strix") || lo.includes("crosshair")) {
    return {
      id: "rog",
      brand: "ASUS ROG",
      subProduct: lo.includes("strix") ? "ROG STRIX" : lo.includes("maximus") ? "ROG MAXIMUS" : "REPUBLIC OF GAMERS",
      tierTag: "ROG",
      logo: rogMark,
      logoMode: "mono",
      secondaryLogo: asusFull,
      secondaryMode: "mono",
      accentHex: "#E60023",
    };
  }
  if (lo.includes("asus") || lo.includes("asustek")) {
    return {
      id: "asus",
      brand: "ASUS",
      subProduct: lo.includes("tuf") ? "TUF GAMING" : lo.includes("proart") ? "PROART" : lo.includes("prime") ? "PRIME" : undefined,
      logo: asusFull,
      logoMode: "mono",
      accentHex: "#0099FF",
    };
  }
  if (lo.includes("aorus")) {
    return {
      id: "aorus",
      brand: "AORUS",
      subProduct: "GIGABYTE AORUS",
      tierTag: "AORUS",
      logo: gigabyteLogo,
      logoMode: "color",
      accentHex: "#FF6400",
    };
  }
  if (lo.includes("gigabyte")) {
    return {
      id: "gigabyte",
      brand: "GIGABYTE",
      logo: gigabyteLogo,
      logoMode: "color",
      accentHex: "#005DAA",
    };
  }
  if (lo.includes("msi") || lo.includes("micro-star")) {
    return {
      id: "msi",
      brand: "MSI",
      subProduct: lo.includes("meg") ? "MEG SERIES" : lo.includes("mpg") ? "MPG SERIES" : lo.includes("mag") ? "MAG SERIES" : undefined,
      logo: msiFull,
      logoMode: "mono",
      secondaryLogo: msiMark,
      secondaryMode: "mono",
      accentHex: "#E60012",
    };
  }
  if (lo.includes("asrock")) {
    return {
      id: "asrock",
      brand: "ASRock",
      subProduct: lo.includes("taichi") ? "TAICHI" : lo.includes("steel legend") ? "STEEL LEGEND" : lo.includes("phantom") ? "PHANTOM GAMING" : undefined,
      logo: asrockLogo,
      logoMode: "color",
      accentHex: "#79BD28",
    };
  }
  if (lo.includes("evga")) {
    return { id: "evga", brand: "EVGA", logo: evgaLogo, logoMode: "color", accentHex: "#3B82F6" };
  }
  if (lo.includes("biostar")) {
    return { id: "biostar", brand: "BIOSTAR", logo: biostarLogo, logoMode: "color", accentHex: "#EF3B40" };
  }
  if (lo.includes("supermicro")) {
    return { id: "supermicro", brand: "Supermicro", logo: supermicroLogo, logoMode: "mono", accentHex: "#3B82F6" };
  }
  if (lo.includes("nzxt")) {
    return { id: "nzxt", brand: "NZXT", logo: nzxtLogo, logoMode: "mono", accentHex: "#A855F7" };
  }

  // RAM & Storage manufacturers (with sub-product lines!)
  if (lo.includes("g.skill") || lo.includes("gskill") || lo.includes("f3-") || lo.includes("f4-") || lo.includes("f5-")) {
    return {
      id: "gskill",
      brand: "G.SKILL",
      subProduct: lo.includes("trident") ? "TRIDENT Z" : lo.includes("ripjaws") ? "RIPJAWS" : lo.includes("flare") ? "FLARE X" : "PERFORMANCE MEMORY",
      tierTag: "G.SKILL",
      logo: null,
      logoMode: "mono",
      accentHex: "#E11D48",
      wordmarkFallback: "G.SKILL",
    };
  }
  if (lo.includes("corsair")) {
    return {
      id: "corsair",
      brand: "CORSAIR",
      subProduct: lo.includes("dominator") ? "DOMINATOR" : lo.includes("vengeance") ? "VENGEANCE" : lo.includes("mp6") || lo.includes("mp7") ? "FORCE MP NVMe" : undefined,
      logo: corsairFull,
      logoMode: "mono",
      secondaryLogo: corsairMark,
      secondaryMode: "mono",
      accentHex: "#F5C518",
    };
  }
  if (lo.includes("hyperx")) {
    return { id: "hyperx", brand: "HyperX", logo: hyperxLogo, logoMode: "mono", accentHex: "#EF4444" };
  }
  if (lo.includes("kingston") || lo.includes("fury")) {
    return {
      id: "kingston",
      brand: "Kingston",
      subProduct: lo.includes("fury") ? "KINGSTON FURY" : lo.includes("kc3000") || lo.includes("nv2") || lo.includes("nv3") ? "NVMe SSD" : undefined,
      logo: kingstonLogo,
      logoMode: "mono",
      accentHex: "#E60023",
    };
  }
  if (lo.includes("crucial") || lo.includes("ct") && kind === "ssd") {
    return {
      id: "crucial",
      brand: "Crucial",
      subProduct: lo.includes("t700") || lo.includes("t705") ? "T700 Gen5" : lo.includes("p5") ? "P5 PLUS" : lo.includes("p3") ? "P3 PLUS" : lo.includes("ballistix") ? "BALLISTIX" : "BY MICRON",
      tierTag: "CRUCIAL",
      logo: micronLogo,
      logoMode: "mono",
      accentHex: "#0077C8",
      wordmarkFallback: "crucial",
    };
  }
  if (lo.includes("micron")) {
    return { id: "micron", brand: "Micron", logo: micronLogo, logoMode: "mono", accentHex: "#0077C8" };
  }
  if (lo.includes("samsung") || lo.includes("mzvl") || lo.includes("mz-v")) {
    return {
      id: "samsung",
      brand: "Samsung",
      subProduct: lo.includes("990") ? "990 PRO NVMe" : lo.includes("980") ? "980 PRO NVMe" : lo.includes("970") ? "970 EVO NVMe" : lo.includes("870") ? "870 EVO SSD" : undefined,
      logo: samsungFull,
      logoMode: "color",
      accentHex: "#1428A0",
    };
  }
  if (lo.includes("hynix") || lo.includes("hyn") || lo.includes("sk hynix") || lo.includes("bc711") || lo.includes("p41") || lo.includes("p31")) {
    return {
      id: "skhynix",
      brand: "SK hynix",
      subProduct: lo.includes("p41") ? "PLATINUM P41" : lo.includes("p31") ? "GOLD P31" : undefined,
      logo: skhynixLogo,
      logoMode: "color",
      accentHex: "#E31837",
    };
  }
  if (lo.includes("wd_black") || lo.includes("wd black") || lo.includes("sn850") || lo.includes("sn770") || lo.includes("western digital") || /\bwdc?\b/.test(lo)) {
    const isBlack = lo.includes("black") || lo.includes("sn850") || lo.includes("sn770");
    return {
      id: "wd",
      brand: isBlack ? "WD_BLACK" : "Western Digital",
      subProduct: isBlack ? "WD_BLACK GAMING" : lo.includes("blue") || lo.includes("sn580") ? "WD BLUE" : lo.includes("red") ? "WD RED" : undefined,
      tierTag: isBlack ? "WD_BLACK" : undefined,
      logo: wdFull,
      logoMode: "color",
      secondaryLogo: wdMark,
      secondaryMode: "mono",
      accentHex: isBlack ? "#F59E0B" : "#0095D5",
    };
  }
  if (lo.includes("seagate") || lo.includes("firecuda") || lo.includes("barracuda") || lo.includes("ironwolf") || lo.startsWith("st1") || lo.startsWith("st2") || lo.startsWith("st4")) {
    return {
      id: "seagate",
      brand: "Seagate",
      subProduct: lo.includes("firecuda") ? "FIRECUDA" : lo.includes("ironwolf") ? "IRONWOLF" : lo.includes("barracuda") ? "BARRACUDA" : undefined,
      logo: seagateFull,
      logoMode: "color-dark-text",
      secondaryLogo: seagateMark,
      secondaryMode: "mono",
      accentHex: "#6EBE49",
    };
  }
  if (lo.includes("sandisk")) {
    return { id: "sandisk", brand: "SanDisk", logo: sandiskLogo, logoMode: "mono", accentHex: "#E11D48" };
  }
  if (lo.includes("kioxia")) {
    return { id: "kioxia", brand: "KIOXIA", logo: kioxiaLogo, logoMode: "mono", accentHex: "#E60023" };
  }
  if (lo.includes("adata") || lo.includes("xpg")) {
    return {
      id: "adata",
      brand: lo.includes("xpg") ? "XPG · ADATA" : "ADATA",
      subProduct: lo.includes("xpg") ? "XPG GAMING" : undefined,
      logo: adataLogo,
      logoMode: "color",
      accentHex: "#00A0E9",
    };
  }
  if (lo.includes("lexar")) {
    return { id: "lexar", brand: "Lexar", logo: lexarLogo, logoMode: "color-dark-text", accentHex: "#D82D27" };
  }
  if (lo.includes("patriot") || lo.includes("viper")) {
    return {
      id: "patriot",
      brand: "Patriot",
      subProduct: lo.includes("viper") ? "VIPER GAMING" : undefined,
      logo: patriotLogo,
      logoMode: "color",
      accentHex: "#EF4444",
    };
  }
  if (lo.includes("toshiba")) {
    return { id: "toshiba", brand: "Toshiba", logo: toshibaLogo, logoMode: "mono", accentHex: "#E60023" };
  }
  if (lo.includes("sabrent")) {
    return { id: "sabrent", brand: "SABRENT", subProduct: lo.includes("rocket") ? "ROCKET NVMe" : undefined, logo: null, logoMode: "mono", accentHex: "#38BDF8", wordmarkFallback: "SABRENT" };
  }
  if (lo.includes("solidigm")) {
    return { id: "solidigm", brand: "SOLIDIGM", logo: null, logoMode: "mono", accentHex: "#6366F1", wordmarkFallback: "SOLIDIGM" };
  }
  if (lo.includes("team") || lo.includes("t-force")) {
    return { id: "teamgroup", brand: "TEAMGROUP", subProduct: lo.includes("t-force") ? "T-FORCE" : undefined, logo: null, logoMode: "mono", accentHex: "#EF4444", wordmarkFallback: "TEAMGROUP" };
  }
  if (lo.includes("pny")) {
    return { id: "pny", brand: "PNY", subProduct: lo.includes("xlr8") ? "XLR8 GAMING" : undefined, logo: null, logoMode: "mono", accentHex: "#3B82F6", wordmarkFallback: "PNY" };
  }

  // PC OEMs, Audio, Network, Displays, Cooling/PSU
  if (lo.includes("alienware")) return { id: "alienware", brand: "Alienware", logo: alienwareLogo, logoMode: "mono", accentHex: "#38BDF8" };
  if (lo.includes("dell")) return { id: "dell", brand: "Dell", logo: dellLogo, logoMode: "mono", accentHex: "#007DB8" };
  if (lo.includes("hewlett") || /\bhp\b/.test(lo) || lo.includes("omen")) return { id: "hp", brand: lo.includes("omen") ? "HP OMEN" : "HP", logo: hpLogo, logoMode: "mono", accentHex: "#0096D6" };
  if (lo.includes("lenovo") || lo.includes("thinkpad") || lo.includes("legion")) return { id: "lenovo", brand: lo.includes("legion") ? "Lenovo Legion" : "Lenovo", logo: lenovoLogo, logoMode: "mono", accentHex: "#E2231A" };
  if (lo.includes("acer") || lo.includes("predator")) return { id: "acer", brand: lo.includes("predator") ? "Acer Predator" : "Acer", logo: acerLogo, logoMode: "mono", accentHex: "#83B81A" };
  if (lo.includes("razer")) return { id: "razer", brand: "Razer", logo: razerLogo, logoMode: "mono", accentHex: "#44D62C" };
  if (lo.includes("framework")) return { id: "framework", brand: "Framework", logo: frameworkLogo, logoMode: "mono", accentHex: "#F59E0B" };
  if (lo.includes("realtek")) return { id: "realtek", brand: "Realtek", logo: realtekLogo, logoMode: "color", accentHex: "#0078AF" };
  if (lo.includes("creative") || lo.includes("sound blaster")) return { id: "creative", brand: "Creative", logo: creativeLogo, logoMode: "mono", accentHex: "#F59E0B" };
  if (lo.includes("dolby")) return { id: "dolby", brand: "Dolby", logo: dolbyLogo, logoMode: "mono", accentHex: "#E5E7EB" };
  if (lo.includes("nvidia")) return { id: "nvidia", brand: "NVIDIA", logo: nvidiaFull, logoMode: "mono", secondaryLogo: nvidiaMark, secondaryMode: "mono", accentHex: "#76B900" };
  if (lo.includes("amd") || lo.includes("radeon") || lo.includes("ryzen")) return { id: "amd", brand: "AMD", logo: amdFull, logoMode: "mono", secondaryLogo: amdMark, secondaryMode: "mono", accentHex: "#ED1C24" };
  if (lo.includes("intel")) return { id: "intel", brand: "Intel", logo: intelFull, logoMode: "color", secondaryLogo: intelMark, secondaryMode: "mono", accentHex: "#0095D5" };
  if (lo.includes("qualcomm") || lo.includes("killer")) return { id: "qualcomm", brand: lo.includes("killer") ? "Killer / Qualcomm" : "Qualcomm", logo: qualcommLogo, logoMode: "mono", accentHex: "#3253DC" };
  if (lo.includes("broadcom")) return { id: "broadcom", brand: "Broadcom", logo: broadcomLogo, logoMode: "mono", accentHex: "#CC092F" };
  if (lo.includes("mediatek")) return { id: "mediatek", brand: "MediaTek", logo: mediatekLogo, logoMode: "mono", accentHex: "#F59E0B" };
  if (lo.includes("lg")) return { id: "lg", brand: "LG", logo: lgLogo, logoMode: "mono", accentHex: "#A50034" };
  if (lo.includes("sony")) return { id: "sony", brand: "Sony", logo: sonyLogo, logoMode: "mono", accentHex: "#E5E7EB" };
  if (lo.includes("benq")) return { id: "benq", brand: "BenQ", logo: benqLogo, logoMode: "color", accentHex: "#6D28D9" };
  if (lo.includes("logitech")) return { id: "logitech", brand: "Logitech", logo: logitechLogo, logoMode: "mono", accentHex: "#00B8FC" };
  if (lo.includes("steelseries")) return { id: "steelseries", brand: "SteelSeries", logo: steelseriesLogo, logoMode: "mono", accentHex: "#F97316" };
  if (lo.includes("seasonic")) return { id: "seasonic", brand: "Seasonic", logo: seasonicLogo, logoMode: "color", accentHex: "#0085CA" };
  if (lo.includes("cooler master")) return { id: "coolermaster", brand: "Cooler Master", logo: coolermasterLogo, logoMode: "mono", accentHex: "#8B5CF6" };
  if (lo.includes("thermaltake")) return { id: "thermaltake", brand: "Thermaltake", logo: thermaltakeLogo, logoMode: "mono", accentHex: "#EF4444" };
  if (lo.includes("be quiet")) return { id: "bequiet", brand: "be quiet!", logo: bequietLogo, logoMode: "color-dark-text", accentHex: "#EE7F00" };
  if (lo.includes("microsoft") || lo.includes("windows")) return { id: "windows", brand: "Microsoft", logo: windowsLogo, logoMode: "mono", accentHex: "#00A4EF" };

  return {
    id: "generic",
    brand: kind === "ram" ? "DDR Memory" : kind === "ssd" ? "Storage Drive" : kind === "mobo" ? "Mainboard" : "Hardware",
    logo: null,
    logoMode: "mono",
    accentHex: "#34D399",
  };
}
