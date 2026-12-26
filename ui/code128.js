/* Code 128 barcode — مولّد باركود يعمل بدون إنترنت (بديل JsBarcode) */
(function (global) {
    var P = ['212222','222122','222221','121223','121322','131222','122213','122312','132212','221213','221312','231212','112232','122132','122231','113222','123122','123221','223211','221132','221231','213212','223112','312131','311222','321122','321221','312212','322112','322211','212123','212321','232121','111323','131123','131321','112313','132113','132311','211313','231113','231311','112133','112331','132131','113123','113321','133121','313121','211331','231131','213113','213311','213131','311123','311321','331121','312113','312311','332111','314111','221411','431111','111224','111422','121124','121421','141122','141221','112214','112412','122114','122411','142112','142211','241211','221114','413111','241112','134111','111242','121142','121241','114212','124112','124211','411212','421112','421211','212141','214121','412121','111143','111341','131141','114113','114311','411113','411311','113141','114131','311141','411131','211412','211214','211232'];
    var STOP = '2331112';

    function encode(value) {
        var s = String(value == null ? '' : value);
        var codes = [];
        if (/^\d+$/.test(s) && s.length % 2 === 0) {
            codes.push(105);
            for (var i = 0; i < s.length; i += 2) codes.push(parseInt(s.substr(i, 2), 10));
        } else {
            codes.push(104);
            for (var j = 0; j < s.length; j++) {
                var cc = s.charCodeAt(j);
                if (cc >= 32 && cc <= 126) codes.push(cc - 32);
            }
        }
        var sum = codes[0];
        for (var k = 1; k < codes.length; k++) sum += codes[k] * k;
        codes.push(sum % 103);
        return codes;
    }

    function widths(value) {
        var codes = encode(value), out = '';
        for (var i = 0; i < codes.length; i++) out += P[codes[i]];
        return out + STOP;
    }

    function draw(svg, value, opts) {
        opts = opts || {};
        var w = opts.width || 1.4, h = opts.height || 28, quiet = 10;
        var fs = opts.fontSize || 10, show = opts.displayValue !== false;
        var seq = widths(value), x = quiet * w, bars = '', isBar = true;
        for (var i = 0; i < seq.length; i++) {
            var len = parseInt(seq.charAt(i), 10) * w;
            if (isBar) bars += '<rect x="' + x.toFixed(3) + '" y="0" width="' + len.toFixed(3) + '" height="' + h + '" fill="#000"/>';
            x += len; isBar = !isBar;
        }
        var total = x + quiet * w, th = h + (show ? fs + 4 : 0);
        var txt = show ? '<text x="' + (total / 2).toFixed(2) + '" y="' + (h + fs + 1) + '" font-size="' + fs + '" text-anchor="middle" font-family="Arial, sans-serif" fill="#000">' + String(value).replace(/&/g, '&amp;').replace(/</g, '&lt;') + '</text>' : '';
        svg.setAttribute('viewBox', '0 0 ' + total.toFixed(2) + ' ' + th);
        svg.setAttribute('preserveAspectRatio', 'xMidYMid meet');
        svg.innerHTML = bars + txt;
    }

    global.Code128 = { widths: widths, encode: encode, draw: draw };
})(window);
