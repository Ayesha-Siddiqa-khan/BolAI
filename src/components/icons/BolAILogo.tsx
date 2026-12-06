import logo from "../../assets/bolai-logo.png";

/** The BOL AI logo (raster, supplied by the owner). */
const BolAILogo = ({
  width,
  height,
  className,
}: {
  width?: number;
  height?: number;
  className?: string;
}) => (
  <img
    src={logo}
    width={width}
    height={height}
    className={className}
    alt="BOL AI"
    draggable={false}
  />
);

export default BolAILogo;
