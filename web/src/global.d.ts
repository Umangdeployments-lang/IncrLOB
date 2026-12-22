// Global type declarations for JSX

import React from 'react'

declare global {
  namespace JSX {
    interface IntrinsicElements {
      // SVG elements
      svg: React.SVGProps<SVGSVGElement>
      path: React.SVGProps<SVGPathElement>
      g: React.SVGProps<SVGGElement>
      circle: React.SVGProps<SVGCircleElement>
      rect: React.SVGProps<SVGRectElement>
      line: React.SVGProps<SVGLineElement>
      text: React.SVGProps<SVGTextElement>
      tspan: React.SVGProps<SVGTSpanElement>
      defs: React.SVGProps<SVGDefsElement>
      linearGradient: React.SVGProps<SVGLinearGradientElement>
      radialGradient: React.SVGProps<SVGRadialGradientElement>
      stop: React.SVGProps<SVGStopElement>
      polygon: React.SVGProps<SVGPolygonElement>
      polyline: React.SVGProps<SVGPolylineElement>
      ellipse: React.SVGProps<SVGEllipseElement>
      use: React.SVGProps<SVGUseElement>
      symbol: React.SVGProps<SVGSymbolElement>
      marker: React.SVGProps<SVGMarkerElement>
      pattern: React.SVGProps<SVGPatternElement>
      mask: React.SVGProps<SVGMaskElement>
      clipPath: React.SVGProps<SVGClipPathElement>
      filter: React.SVGProps<SVGFilterElement>
      feBlend: React.SVGProps<SVGFEBlendElement>
      feColorMatrix: React.SVGProps<SVGFEColorMatrixElement>
      feComponentTransfer: React.SVGProps<SVGFEComponentTransferElement>
      feComposite: React.SVGProps<SVGFECompositeElement>
      feConvolveMatrix: React.SVGProps<SVGFEConvolveMatrixElement>
      feDiffuseLighting: React.SVGProps<SVGFEDiffuseLightingElement>
      feDisplacementMap: React.SVGProps<SVGFEDisplacementMapElement>
      feDistantLight: React.SVGProps<SVGFEDistantLightElement>
      feFlood: React.SVGProps<SVGFEFloodElement>
      feFuncA: React.SVGProps<SVGFEFuncAElement>
      feFuncB: React.SVGProps<SVGFEFuncBElement>
      feFuncG: React.SVGProps<SVGFEFuncGElement>
      feFuncR: React.SVGProps<SVGFEFuncRElement>
      feGaussianBlur: React.SVGProps<SVGFEGaussianBlurElement>
      feImage: React.SVGProps<SVGFEImageElement>
      feMerge: React.SVGProps<SVGFEMergeElement>
      feMergeNode: React.SVGProps<SVGFEMergeNodeElement>
      feMorphology: React.SVGProps<SVGFEMorphologyElement>
      feOffset: React.SVGProps<SVGFEOffsetElement>
      fePointLight: React.SVGProps<SVGFEPointLightElement>
      feSpecularLighting: React.SVGProps<SVGFESpecularLightingElement>
      feSpotLight: React.SVGProps<SVGFESpotLightElement>
      feTile: React.SVGProps<SVGFETileElement>
      feTurbulence: React.SVGProps<SVGFETurbulenceElement>
      foreignObject: React.SVGProps<SVGForeignObjectElement>
      animate: React.SVGProps<SVGAnimateElement>
      animateMotion: React.SVGProps<SVGAnimateMotionElement>
      animateTransform: React.SVGProps<SVGAnimateTransformElement>
      set: React.SVGProps<SVGSetElement>
      mpath: React.SVGProps<SVGMPathElement>
      title: React.SVGProps<SVGTitleElement>
      desc: React.SVGProps<SVGDescElement>
      metadata: React.SVGProps<SVGMetadataElement>
      view: React.SVGProps<SVGViewElement>
    }
  }
}

export {}